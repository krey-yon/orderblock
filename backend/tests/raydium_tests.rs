use base64::{Engine as _, engine::general_purpose::STANDARD};
use orderblock_backend::decoder::decode_trade_transaction;
use orderblock_backend::decoder::dlmm::{DecodedSwapEvent, RpcTransaction, SPL_TOKEN_PROGRAM_ID};
use orderblock_backend::venues::{RAYDIUM_CLMM, RAYDIUM_LAUNCHLAB, RAYDIUM_STABLE};
use serde_json::{Value, json};

const WSOL: &str = "So11111111111111111111111111111111111111112";
const USDC: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
const USDT: &str = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";

fn decode(tx: &RpcTransaction) -> Vec<DecodedSwapEvent> {
    decode_trade_transaction(&tx.transaction.signatures[0], tx).swaps
}

#[test]
fn replays_mainnet_raydium_swaps_at_their_execution_paths() {
    for (source, venue, path, variant, amount_in, amount_out) in [
        (
            include_str!("fixtures/raydium_amm_v4.json"),
            "raydium_amm_v4",
            "5.7",
            "swap_base_in_v2",
            771_677,
            13_322_464,
        ),
        (
            include_str!("fixtures/raydium_cpmm.json"),
            "raydium_cpmm",
            "1.0",
            "swap_base_input",
            8_010_000,
            9_975_346_625,
        ),
        (
            include_str!("fixtures/raydium_clmm.json"),
            "raydium_clmm",
            "3.0",
            "swap",
            19_503_463,
            18_757_192,
        ),
        (
            include_str!("fixtures/raydium_launchlab.json"),
            "raydium_launchlab",
            "1.4",
            "buy_exact_in",
            196_544,
            67_928_104_994,
        ),
        (
            include_str!("fixtures/raydium_stable_swap.json"),
            "raydium_stable",
            "0.8",
            "swap_base_in",
            4_080_232,
            4_075_830,
        ),
    ] {
        let tx = serde_json::from_str(source).unwrap();
        let swaps = decode(&tx);
        let market: Vec<_> = swaps.iter().filter(|swap| swap.venue == venue).collect();
        assert_eq!(market.len(), 1, "{venue}");
        let swap = market[0];
        assert_eq!(swap.instruction_path, path);
        assert_eq!(swap.variant, variant);
        assert_eq!(
            (swap.raw_amount_in, swap.raw_amount_out),
            (amount_in, amount_out)
        );
    }

    let tx = serde_json::from_str(include_str!("fixtures/raydium_launchlab.json")).unwrap();
    let swaps = decode(&tx);
    let entries: Vec<_> = swaps
        .iter()
        .filter(|swap| swap.venue.starts_with("raydium_"))
        .collect();
    assert_eq!(
        entries
            .iter()
            .map(|swap| swap.instruction_path.as_str())
            .collect::<Vec<_>>(),
        ["1.4", "1.13"]
    );

    let stable_route =
        serde_json::from_str(include_str!("fixtures/raydium_stable_swap.json")).unwrap();
    let swaps = decode(&stable_route);
    assert_eq!(swaps.len(), 2);
    assert_eq!(swaps[0].venue, "raydium_clmm");
    assert_eq!(swaps[0].variant, "swap_v2");
    assert_eq!(swaps[0].mint_out, swaps[1].mint_in);
    assert_eq!(swaps[0].raw_amount_out, swaps[1].raw_amount_in);

    let withdrawal =
        serde_json::from_str(include_str!("fixtures/raydium_stable_withdraw.json")).unwrap();
    assert!(decode(&withdrawal).is_empty());
}

fn transfer(program: usize, from: usize, mint: usize, to: usize, amount: u64, depth: u32) -> Value {
    let mut data = vec![12];
    data.extend_from_slice(&amount.to_le_bytes());
    data.push(6);
    json!({"programIdIndex":program,"accounts":[from,mint,to,0],"data":bs58::encode(data).into_string(),"stackHeight":depth})
}

#[test]
fn stable_amm_matches_vaults_in_current_and_legacy_swaps() {
    let accounts = [
        vec![10, 1, 2, 3, 4, 5, 6, 7, 0],
        vec![10, 1, 2, 5, 3, 4, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6, 7, 0],
        vec![10, 1, 2, 5, 5, 3, 4, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6, 7, 0],
    ];
    for (layout, opcode, input, output, expected_direction) in [
        (
            &accounts[0],
            9,
            transfer(10, 6, 8, 3, 200, 2),
            transfer(10, 4, 9, 7, 197, 2),
            true,
        ),
        (
            &accounts[0],
            11,
            transfer(10, 6, 9, 4, 200, 2),
            transfer(10, 3, 8, 7, 197, 2),
            false,
        ),
        (
            &accounts[1],
            11,
            transfer(10, 6, 8, 3, 200, 2),
            transfer(10, 4, 9, 7, 197, 2),
            true,
        ),
        (
            &accounts[2],
            11,
            transfer(10, 6, 8, 3, 200, 2),
            transfer(10, 4, 9, 7, 197, 2),
            true,
        ),
    ] {
        let mut data = [0; 17];
        data[0] = opcode;
        let mut tx: RpcTransaction = serde_json::from_value(json!({
            "slot": 20, "blockTime": 100,
            "transaction": { "signatures": ["stable"], "message": {
                "accountKeys": ["trader", "pool", "authority", "coin-vault", "pc-vault", "model",
                  "user-in", "user-out", USDC, USDT, SPL_TOKEN_PROGRAM_ID, RAYDIUM_STABLE],
                "instructions": [{"programIdIndex": 11, "accounts": layout, "data": bs58::encode(data).into_string()}]
            }},
            "meta": {"innerInstructions": [{"index": 0, "instructions": [input, output]}]}
        })).unwrap();
        let fills = decode(&tx);
        assert_eq!(fills.len(), 1);
        assert_eq!(fills[0].venue, "raydium_stable");
        assert_eq!(fills[0].pool_pubkey, "pool");
        assert_eq!(fills[0].trader_wallet, "trader");
        assert_eq!(fills[0].swap_for_y, expected_direction);
        assert_eq!(
            (
                fills[0].token_x_mint.as_str(),
                fills[0].token_y_mint.as_str()
            ),
            (USDC, USDT)
        );
        assert_eq!(
            (fills[0].raw_amount_in, fills[0].raw_amount_out),
            (200, 197)
        );

        tx.meta.as_mut().unwrap().err = Some(json!({"InstructionError": [0, "Custom"]}));
        assert!(decode(&tx).is_empty());
    }
}

#[test]
fn internal_clmm_router_records_each_hop_with_a_distinct_ordinal() {
    let mut data = [0; 24];
    data[..8].copy_from_slice(&[69, 125, 115, 218, 245, 186, 242, 196]);
    let tx: RpcTransaction = serde_json::from_value(json!({
        "slot": 20, "blockTime": 100,
        "transaction": { "signatures": ["clmm-two-hop"], "message": {
            "accountKeys": ["payer", "user-in", WSOL, SPL_TOKEN_PROGRAM_ID, "token-2022", "memo",
                "config-a", "pool-a", "user-bridge", "vault-a-in", "vault-a-out", USDC, "observ-a",
                "tick-array-a", "config-b", "pool-b", "user-out", "vault-b-in", "vault-b-out", USDT,
                "observ-b", "tick-array-b", RAYDIUM_CLMM],
            "instructions": [{"programIdIndex": 22, "accounts": (0..22).collect::<Vec<_>>(), "data": bs58::encode(data).into_string()}]
        }},
        "meta": {"innerInstructions": [{"index": 0, "instructions": [
            transfer(3, 1, 2, 9, 200, 2),
            transfer(3, 1, 2, 9, 777, 3),
            transfer(3, 10, 11, 8, 184, 2),
            transfer(3, 8, 11, 17, 184, 2),
            transfer(3, 18, 19, 16, 180, 2)
        ]}]}
    })).unwrap();
    let fills = decode(&tx);
    assert_eq!(fills.len(), 2);
    assert_eq!(fills[0].instruction_path, fills[1].instruction_path);
    assert_eq!((fills[0].event_ordinal, fills[1].event_ordinal), (0, 1));
    assert_eq!(
        (fills[0].pool_pubkey.as_str(), fills[1].pool_pubkey.as_str()),
        ("pool-a", "pool-b")
    );
    assert_eq!(
        (fills[0].mint_out.as_str(), fills[1].mint_in.as_str()),
        (USDC, USDC)
    );
    assert_eq!(
        (
            fills[0].raw_amount_in,
            fills[0].raw_amount_out,
            fills[1].raw_amount_in,
            fills[1].raw_amount_out
        ),
        (200, 184, 184, 180)
    );
}

fn synthetic_raydium_tx(program: &str, raw: &[u8]) -> RpcTransaction {
    serde_json::from_value(json!({
        "slot": 88, "blockTime": 4321,
        "transaction": {"signatures": ["raydium-synthetic"], "message": {
            "accountKeys": ["router-program", program, SPL_TOKEN_PROGRAM_ID],
            "instructions": [{"programIdIndex": 0, "accounts": [], "data": "1", "stackHeight": 1}]
        }},
        "meta": {"innerInstructions": [{"index": 0, "instructions": [
            {"programIdIndex": 1, "accounts": [2], "data": bs58::encode(raw).into_string(), "stackHeight": 2}
        ]}]}
    })).unwrap()
}

#[test]
fn launchlab_known_non_swap_discriminators_are_suppressed_and_unknowns_recorded() {
    let fixture =
        serde_json::from_str::<RpcTransaction>(include_str!("fixtures/raydium_launchlab.json"))
            .unwrap();
    let decoded = decode_trade_transaction(&fixture.transaction.signatures[0], &fixture);
    assert!(!decoded.swaps.is_empty());
    assert!(decoded.unknown_variants.is_empty());

    for disc in [
        [26, 97, 138, 203, 132, 171, 141, 252],  // claim_creator_fee
        [67, 153, 175, 39, 218, 16, 38, 32],     // initialize_v2
        [152, 164, 119, 240, 213, 235, 252, 21], // migrate_fee_vault
        [236, 77, 154, 138, 32, 145, 127, 219],  // remove_platform_curve_rule
    ] {
        let mut raw = disc.to_vec();
        raw.extend_from_slice(&[0xaa, 0xbb]);
        let tx = synthetic_raydium_tx(RAYDIUM_LAUNCHLAB, &raw);
        let out = decode_trade_transaction("raydium-synthetic", &tx);
        assert!(out.swaps.is_empty());
        assert!(out.unknown_variants.is_empty());
    }

    let unknown = vec![0xca, 0xfe, 0xba, 0xbe, 0x10, 0x1b, 0x40, 0x99, 0x01];
    let tx = synthetic_raydium_tx(RAYDIUM_LAUNCHLAB, &unknown);
    let out = decode_trade_transaction("raydium-synthetic", &tx);
    assert!(out.swaps.is_empty());
    assert_eq!(out.unknown_variants.len(), 1);
    let record = &out.unknown_variants[0];
    assert_eq!(record.signature, "raydium-synthetic");
    assert_eq!(record.instruction_path, "0.0");
    assert_eq!(record.discriminator_hex, "cafebabe101b4099");
    assert_eq!(record.slot, 88);
    assert_eq!(record.block_time, Some(4321));
    assert_eq!(record.raw_b64, STANDARD.encode(&unknown));
}

#[test]
fn stable_known_non_swap_opcodes_are_suppressed_and_unknowns_recorded() {
    for source in [
        include_str!("fixtures/raydium_stable_swap.json"),
        include_str!("fixtures/raydium_stable_withdraw.json"),
    ] {
        let tx: RpcTransaction = serde_json::from_str(source).unwrap();
        let out = decode_trade_transaction(&tx.transaction.signatures[0], &tx);
        assert!(out.unknown_variants.is_empty());
    }

    for opcode in [0u8, 3, 4, 10] {
        let tx = synthetic_raydium_tx(RAYDIUM_STABLE, &[opcode, 0, 0, 0, 0]);
        let out = decode_trade_transaction("raydium-synthetic", &tx);
        assert!(out.swaps.is_empty());
        assert!(out.unknown_variants.is_empty(), "opcode {opcode}");
    }

    let unknown = vec![0xfe, 0xed, 0xfa, 0xce, 0x01, 0x02, 0x03, 0x04, 0x05];
    let tx = synthetic_raydium_tx(RAYDIUM_STABLE, &unknown);
    let out = decode_trade_transaction("raydium-synthetic", &tx);
    assert!(out.swaps.is_empty());
    assert_eq!(out.unknown_variants.len(), 1);
    let record = &out.unknown_variants[0];
    assert_eq!(record.signature, "raydium-synthetic");
    assert_eq!(record.instruction_path, "0.0");
    assert_eq!(record.discriminator_hex, "feedface01020304");
    assert_eq!(record.slot, 88);
    assert_eq!(record.block_time, Some(4321));
    assert_eq!(record.raw_b64, STANDARD.encode(&unknown));
}

#[test]
fn unknown_variants_recorded_only_for_unrecognized_raydium_instructions() {
    for source in [
        include_str!("fixtures/raydium_clmm.json"),
        include_str!("fixtures/raydium_cpmm.json"),
    ] {
        let tx: RpcTransaction = serde_json::from_str(source).unwrap();
        let decoded = decode_trade_transaction(&tx.transaction.signatures[0], &tx);
        assert!(!decoded.swaps.is_empty());
        assert!(decoded.unknown_variants.is_empty());
    }

    let withdrawal: RpcTransaction =
        serde_json::from_str(include_str!("fixtures/raydium_stable_withdraw.json")).unwrap();
    let withdrawal_out =
        decode_trade_transaction(&withdrawal.transaction.signatures[0], &withdrawal);
    assert!(withdrawal_out.swaps.is_empty());
    assert!(withdrawal_out.unknown_variants.is_empty());

    let known_non_swap = [46, 156, 243, 118, 13, 205, 251, 178];
    let tx = synthetic_raydium_tx(RAYDIUM_CLMM, &known_non_swap);
    assert!(
        decode_trade_transaction("raydium-synthetic", &tx)
            .unknown_variants
            .is_empty()
    );

    let unknown = vec![0xca, 0xfe, 0xba, 0xbe, 0x10, 0x20, 0x30, 0x40, 0x01];
    let tx = synthetic_raydium_tx(RAYDIUM_CLMM, &unknown);
    let out = decode_trade_transaction("raydium-synthetic", &tx);
    assert!(out.swaps.is_empty());
    assert_eq!(out.unknown_variants.len(), 1);
    let record = &out.unknown_variants[0];
    assert_eq!(record.signature, "raydium-synthetic");
    assert_eq!(record.instruction_path, "0.0");
    assert_eq!(record.discriminator_hex, "cafebabe10203040");
    assert_eq!(record.slot, 88);
    assert_eq!(record.block_time, Some(4321));
    assert_eq!(record.raw_b64, STANDARD.encode(&unknown));
}
