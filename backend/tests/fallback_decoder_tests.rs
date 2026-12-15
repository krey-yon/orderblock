use orderblock_backend::decoder::decode_trade_transaction;
use orderblock_backend::decoder::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DLMM_PROGRAM_ID, IX_SWAP2, RpcCompiledInstruction,
    RpcInnerInstructionGroup, RpcTokenBalance, RpcTransaction, RpcTxEnvelope, RpcTxMessage,
    RpcTxMeta, RpcUiTokenAmount, SPL_TOKEN_PROGRAM_ID, SWAP_EVENT_DISCRIMINATOR,
    SWAP2_EVENT_DISCRIMINATOR,
};

const TRADER: &str = "MfDuWeqSHEqTFVYZ7LoexgAK9dxk7cy4DFJWjWMGVWa";
const POOL: &str = "13MEx6gjRadJNUdmToaGSzgeWHLH7FzScUQS9Mc5nYF5";
const MINT_SOL: &str = "So11111111111111111111111111111111111111112";
const MINT_USDC: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
const TRADER_ATA_A: &str = "3dzKk7KbsgMG9YFwCukuA8Lvt8nENzd6Ueu6MPnGDoNh";
const TRADER_ATA_B: &str = "4wXDXpGdbmenuxFrZc3ewykmipMDXyvP9RxcQasdJVCs";
const VAULT_A: &str = "HmkqB1cRoL49u4rdD3fpSZz35pp5ZMTB8NVojduYDC3N";
const VAULT_B: &str = "9GTj99g9tbz9U6UYDsX6YeRTgUnkYG6GTnHv3qLa5aXq";
const WHIRLPOOL: &str = "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc";

fn token_transfer(
    src: usize,
    dst: usize,
    amount: u64,
    stack_height: u32,
) -> RpcCompiledInstruction {
    let mut raw = vec![3u8];
    raw.extend_from_slice(&amount.to_le_bytes());
    RpcCompiledInstruction {
        program_id_index: 9,
        accounts: vec![src, dst],
        data: bs58::encode(raw).into_string(),
        stack_height: Some(stack_height),
    }
}

fn token_mint_to(
    mint: usize,
    dst: usize,
    amount: u64,
    stack_height: u32,
) -> RpcCompiledInstruction {
    let mut raw = vec![7u8];
    raw.extend_from_slice(&amount.to_le_bytes());
    RpcCompiledInstruction {
        program_id_index: 9,
        accounts: vec![mint, dst],
        data: bs58::encode(raw).into_string(),
        stack_height: Some(stack_height),
    }
}

fn bal(account_index: usize, mint: &str, owner: &str, decimals: u8) -> RpcTokenBalance {
    token_bal(account_index, mint, owner, decimals, "0")
}

fn token_bal(
    account_index: usize,
    mint: &str,
    owner: &str,
    decimals: u8,
    amount: &str,
) -> RpcTokenBalance {
    RpcTokenBalance {
        account_index,
        mint: mint.to_string(),
        owner: Some(owner.to_string()),
        ui_token_amount: RpcUiTokenAmount {
            amount: amount.to_string(),
            decimals,
        },
    }
}

fn build_dex_tx(
    program_id: &str,
    outer_data: Vec<u8>,
    outer_accounts: Vec<usize>,
    inners: Vec<RpcCompiledInstruction>,
) -> RpcTransaction {
    // Key layout:
    // [0] TRADER, [1] POOL, [2] TRADER_ATA_A, [3] TRADER_ATA_B,
    // [4] VAULT_A, [5] VAULT_B, [6] MINT_SOL, [7] MINT_USDC, [8] DEX_PROG, [9] SPL_TOKEN
    let keys = vec![
        TRADER.to_string(),
        POOL.to_string(),
        TRADER_ATA_A.to_string(),
        TRADER_ATA_B.to_string(),
        VAULT_A.to_string(),
        VAULT_B.to_string(),
        MINT_SOL.to_string(),
        MINT_USDC.to_string(),
        program_id.to_string(),
        SPL_TOKEN_PROGRAM_ID.to_string(),
    ];

    RpcTransaction {
        slot: 500_000_001,
        block_time: Some(1_800_000_000),
        transaction: RpcTxEnvelope {
            signatures: vec!["FallbackTestSig11111111111111111111111111111".to_string()],
            message: RpcTxMessage {
                account_keys: keys,
                instructions: vec![RpcCompiledInstruction {
                    program_id_index: 8,
                    accounts: outer_accounts,
                    data: bs58::encode(outer_data).into_string(),
                    stack_height: Some(1),
                }],
            },
        },
        meta: Some(RpcTxMeta {
            err: None,
            inner_instructions: vec![RpcInnerInstructionGroup {
                index: 0,
                instructions: inners,
            }],
            loaded_addresses: None,
            log_messages: None,
            pre_token_balances: vec![
                bal(2, MINT_SOL, TRADER, 9),
                bal(3, MINT_USDC, TRADER, 6),
                bal(4, MINT_SOL, POOL, 9),
                bal(5, MINT_USDC, POOL, 6),
            ],
            post_token_balances: vec![],
        }),
    }
}

#[test]
fn universal_fallback_rescues_upgraded_discriminator_with_bidirectional_transfers() {
    let unknown_disc = vec![0xaa, 0xbb, 0xcc, 0xdd, 0x11, 0x22, 0x33, 0x44, 0, 1];
    let tx = build_dex_tx(
        WHIRLPOOL,
        unknown_disc,
        vec![0, 1, 2, 3, 4, 5],
        vec![
            token_transfer(2, 4, 1_500_000_000, 2),
            token_transfer(5, 3, 210_000_000, 2),
        ],
    );

    let out = decode_trade_transaction("sig_whirl_v3", &tx);
    assert_eq!(out.swaps.len(), 1);
    let swap = &out.swaps[0];
    assert_eq!(swap.venue, "orca_whirlpool");
    assert_eq!(swap.variant, "universal_spl_fallback");
    assert_eq!(swap.pool_pubkey, POOL);
    assert_eq!(swap.trader_wallet, TRADER);
    assert_eq!(swap.mint_in, MINT_SOL);
    assert_eq!(swap.mint_out, MINT_USDC);
    assert_eq!(swap.raw_amount_in, 1_500_000_000);
    assert_eq!(swap.raw_amount_out, 210_000_000);

    assert_eq!(out.unknown_variants.len(), 1);
    assert_eq!(
        out.unknown_variants[0].discriminator_hex,
        "aabbccdd11223344"
    );
}

#[test]
fn universal_fallback_rejects_lp_deposit_withdrawal_and_mint() {
    let disc = vec![0x99, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22];

    // 1. LP Deposit: both transfers go trader -> pool
    let deposit_tx = build_dex_tx(
        WHIRLPOOL,
        disc.clone(),
        vec![0, 1, 2, 3, 4, 5],
        vec![
            token_transfer(2, 4, 1_000_000, 2),
            token_transfer(3, 5, 2_000_000, 2),
        ],
    );
    let out_deposit = decode_trade_transaction("sig_deposit", &deposit_tx);
    assert!(
        out_deposit.swaps.is_empty(),
        "LP deposit must not emit swap"
    );

    // 2. LP Withdrawal / Fee Claim: both transfers go pool -> trader
    let withdraw_tx = build_dex_tx(
        WHIRLPOOL,
        disc.clone(),
        vec![0, 1, 2, 3, 4, 5],
        vec![
            token_transfer(4, 2, 1_000_000, 2),
            token_transfer(5, 3, 2_000_000, 2),
        ],
    );
    let out_withdraw = decode_trade_transaction("sig_withdraw", &withdraw_tx);
    assert!(
        out_withdraw.swaps.is_empty(),
        "LP withdrawal must not emit swap"
    );

    // 3. Transfer + MintTo (not bidirectional swaps)
    let mint_tx = build_dex_tx(
        WHIRLPOOL,
        disc,
        vec![0, 1, 2, 3, 4, 5, 6],
        vec![
            token_transfer(2, 4, 1_000_000, 2),
            token_mint_to(6, 3, 2_000_000, 2),
        ],
    );
    let out_mint = decode_trade_transaction("sig_mint", &mint_tx);
    assert!(out_mint.swaps.is_empty(), "MintTo must not emit swap");
}

#[test]
fn meteora_dlmm_corrupted_event_cpi_falls_back_to_child_spl_transfers() {
    let mut ix_data = IX_SWAP2.to_vec();
    ix_data.extend_from_slice(&[0u8; 16]);

    // Accounts for DLMM swap2: [0]=lb_pair, [6]=token_x_mint, [7]=token_y_mint, [10]=user
    let accounts = vec![1, 9, 9, 9, 9, 9, 6, 7, 9, 9, 0];

    // Corrupted/truncated CPI event under DLMM_PROGRAM_ID
    let mut bad_evt = ANCHOR_EVENT_CPI_TAG.to_vec();
    bad_evt.extend_from_slice(&SWAP2_EVENT_DISCRIMINATOR);
    bad_evt.extend_from_slice(&[1, 2, 3]); // truncated

    let bad_cpi_ix = RpcCompiledInstruction {
        program_id_index: 8,
        accounts: vec![],
        data: bs58::encode(bad_evt).into_string(),
        stack_height: Some(2),
    };

    let tx = build_dex_tx(
        DLMM_PROGRAM_ID,
        ix_data,
        accounts,
        vec![
            token_transfer(2, 4, 900_000_000, 2),
            token_transfer(5, 3, 125_000_000, 2),
            bad_cpi_ix,
        ],
    );

    let out = decode_trade_transaction("sig_dlmm_drift", &tx);
    assert_eq!(out.swaps.len(), 1);
    let swap = &out.swaps[0];
    assert_eq!(swap.venue, "dlmm");
    assert_eq!(swap.variant, "swap2_spl_fallback");
    assert_eq!(swap.mint_in, MINT_SOL);
    assert_eq!(swap.mint_out, MINT_USDC);
    assert_eq!(swap.raw_amount_in, 900_000_000);
    assert_eq!(swap.raw_amount_out, 125_000_000);

    assert!(
        out.unknown_variants
            .iter()
            .any(|u| u.discriminator_hex == "dlmm:event_cpi_drift")
    );
}

fn dlmm_balance_fallback_tx(with_zero_amount_event: bool) -> RpcTransaction {
    let mut ix_data = IX_SWAP2.to_vec();
    ix_data.extend_from_slice(&[0u8; 16]);
    let accounts = vec![1, 1, 4, 5, 2, 3, 6, 7, 1, 1, 0];
    let mut inners = Vec::new();
    if with_zero_amount_event {
        let mut payload = vec![0u8; 129];
        payload[..32].copy_from_slice(&bs58::decode(POOL).into_vec().unwrap());
        payload[32..64].copy_from_slice(&bs58::decode(TRADER).into_vec().unwrap());
        let mut event = ANCHOR_EVENT_CPI_TAG.to_vec();
        event.extend_from_slice(&SWAP_EVENT_DISCRIMINATOR);
        event.extend_from_slice(&payload);
        inners.push(RpcCompiledInstruction {
            program_id_index: 8,
            accounts: vec![],
            data: bs58::encode(event).into_string(),
            stack_height: Some(2),
        });
    }
    let mut tx = build_dex_tx(DLMM_PROGRAM_ID, ix_data, accounts, inners);
    let meta = tx.meta.as_mut().unwrap();
    meta.pre_token_balances = vec![
        token_bal(2, MINT_SOL, TRADER, 9, "1000000000"),
        token_bal(3, MINT_USDC, TRADER, 6, "0"),
    ];
    meta.post_token_balances = vec![
        token_bal(2, MINT_SOL, TRADER, 9, "400000000"),
        token_bal(3, MINT_USDC, TRADER, 6, "125000"),
    ];
    tx
}

#[test]
fn meteora_dlmm_missing_event_falls_back_to_user_token_balances() {
    let tx = dlmm_balance_fallback_tx(false);
    let out = decode_trade_transaction("sig_dlmm_balance_missing", &tx);
    assert_eq!(out.swaps.len(), 1);
    let swap = &out.swaps[0];
    assert_eq!(swap.venue, "dlmm");
    assert_eq!(swap.variant, "swap2_balance_fallback");
    assert_eq!(swap.pool_pubkey, POOL);
    assert_eq!(swap.trader_wallet, TRADER);
    assert_eq!(swap.mint_in, MINT_SOL);
    assert_eq!(swap.mint_out, MINT_USDC);
    assert_eq!(swap.raw_amount_in, 600_000_000);
    assert_eq!(swap.raw_amount_out, 125_000);
    assert!(swap.swap_for_y);
    assert_eq!(out.unknown_variants.len(), 1);
    assert_eq!(out.unknown_variants[0].instruction_path, "0");
    assert_eq!(
        out.unknown_variants[0].discriminator_hex,
        "dlmm:event_cpi_drift"
    );
}

#[test]
fn meteora_dlmm_zero_amount_cpi_event_falls_back_to_user_token_balances() {
    let tx = dlmm_balance_fallback_tx(true);
    let out = decode_trade_transaction("sig_dlmm_balance_zero_event", &tx);
    assert_eq!(out.swaps.len(), 1);
    let swap = &out.swaps[0];
    assert_eq!(swap.variant, "swap2_balance_fallback");
    assert_eq!(swap.pool_pubkey, POOL);
    assert_eq!(swap.trader_wallet, TRADER);
    assert_eq!(swap.raw_amount_in, 600_000_000);
    assert_eq!(swap.raw_amount_out, 125_000);
    assert_eq!(out.unknown_variants.len(), 1);
}

#[test]
fn primary_cpi_event_is_not_double_counted_by_balance_fallback() {
    let tx: RpcTransaction =
        serde_json::from_str(include_str!("fixtures/mainnet_swap2_tx.json")).unwrap();
    let signature = tx.transaction.signatures[0].as_str();
    let out = decode_trade_transaction(signature, &tx);
    assert_eq!(out.swaps.len(), 1);
    assert_eq!(out.swaps[0].variant, "swap2");
    assert!(out.unknown_variants.is_empty());
}
