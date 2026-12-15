use base64::{Engine as _, engine::general_purpose::STANDARD};
use orderblock_backend::decoder::decode_trade_transaction;
use orderblock_backend::decoder::dlmm::{RpcTransaction, SPL_TOKEN_PROGRAM_ID};
use orderblock_backend::venues::{WAVEBREAK, WHIRLPOOL, WHIRLPOOL_IMMUTABLE};
use serde_json::json;

fn fixture(source: &str) -> RpcTransaction {
    serde_json::from_str(source).unwrap()
}

fn decode(tx: &RpcTransaction) -> Vec<orderblock_backend::decoder::dlmm::DecodedSwapEvent> {
    let signature = tx.transaction.signatures.first().unwrap();
    decode_trade_transaction(signature, tx).swaps
}

#[test]
fn decodes_mainnet_legacy_routes_and_wavebreak_by_execution() {
    let legacy_v1 = fixture(include_str!("fixtures/orca_swap_v1.json"));
    let mixed = decode(&legacy_v1);
    let v1: Vec<_> = mixed
        .iter()
        .filter(|swap| swap.venue == "orca_swap_v1")
        .collect();
    assert_eq!(v1.len(), 1);
    assert_eq!(v1[0].raw_amount_in, 17_502);
    assert_eq!(v1[0].raw_amount_out, 306_253);
    assert!(mixed.iter().any(|swap| swap.venue == "damm_v2"));

    let legacy_v2 = fixture(include_str!("fixtures/orca_swap_v2.json"));
    let v2 = decode(&legacy_v2);
    assert_eq!(v2.len(), 4);
    assert_eq!(v2[0].venue, "orca_swap_v2");
    assert_eq!(v2[0].raw_amount_in, 551_059);
    assert_eq!(v2[0].raw_amount_out, 535_329);
    assert!(v2[1..3].iter().all(|swap| swap.venue == "orca_whirlpool"));
    assert_eq!(v2[3].venue, "manifest");
    assert_eq!(v2[3].raw_amount_in, v2[2].raw_amount_out);
    assert_eq!(v2[3].raw_amount_out, 561_581);
    assert_eq!(v2[0].mint_out, v2[1].mint_in);

    let wavebreak = fixture(include_str!("fixtures/orca_wavebreak.json"));
    let curve = decode(&wavebreak);
    assert_eq!(curve.len(), 3);
    assert_eq!(curve[2].venue, "orca_wavebreak");
    assert_eq!(curve[2].variant, "token_sell_exact_in");
    assert_eq!(curve[2].raw_amount_out, 67_868);
    assert_eq!(curve[1].mint_out, curve[2].mint_in);
}

#[test]
fn decodes_direct_whirlpool_variants_and_excludes_positions_and_failures() {
    let mut tx = fixture(include_str!("fixtures/orca_whirlpool.json"));
    let routed = decode(&tx);
    assert_eq!(routed.len(), 2);
    assert_eq!(routed[0].variant, "swap");
    assert_eq!(routed[1].variant, "swap_v2");
    assert_eq!(routed[0].mint_out, routed[1].mint_in);
    assert!(routed.iter().all(|swap| swap.fee_raw > 0));
    let meta = tx.meta.as_mut().unwrap();
    if let Some(logs) = &mut meta.log_messages {
        for line in logs {
            *line = line.replace(WHIRLPOOL, WHIRLPOOL_IMMUTABLE);
        }
    }
    let all_keys = tx.transaction.message.account_keys.iter_mut().chain(
        meta.loaded_addresses
            .iter_mut()
            .flat_map(|loaded| loaded.writable.iter_mut().chain(&mut loaded.readonly)),
    );
    for key in all_keys {
        if key == WHIRLPOOL {
            *key = WHIRLPOOL_IMMUTABLE.into();
        }
    }
    assert!(
        decode(&tx)
            .iter()
            .all(|swap| swap.venue == "orca_whirlpool_immutable")
    );
    assert_eq!(decode(&tx).len(), 2);

    let positions = fixture(include_str!("fixtures/orca_immutable_position.json"));
    assert!(decode(&positions).is_empty());
    tx.meta.as_mut().unwrap().err = Some(json!({"InstructionError": [8, "Custom"]}));
    assert!(decode(&tx).is_empty());
}

#[test]
fn two_hop_swap_v2_retains_each_pool_execution() {
    let to_b58 = |bytes: &[u8]| bs58::encode(bytes).into_string();
    let mut instruction = [0; 59];
    instruction[..8].copy_from_slice(&[186, 143, 209, 29, 254, 2, 194, 117]);
    instruction[24..27].copy_from_slice(&[1, 1, 0]);
    let checked = |from, mint, to, amount: u64| {
        let mut data = vec![12];
        data.extend_from_slice(&amount.to_le_bytes());
        data.push(6);
        json!({"programIdIndex": 15, "accounts": [from, mint, to, 14], "data": to_b58(&data), "stackHeight": 2})
    };
    let tx: RpcTransaction = serde_json::from_value(json!({
        "slot": 19, "blockTime": 90,
        "transaction": {"signatures": ["two-hop"], "message": {
            "accountKeys": ["pool-one", "pool-two", "mint-in", "intermediate", "mint-out",
                "p5", "p6", "p7", "user-in", "vault-in", "vault-one-out", "vault-two-in",
                "vault-out", "user-out", "trader", SPL_TOKEN_PROGRAM_ID, WHIRLPOOL],
            "instructions": [{"programIdIndex": 16, "accounts": (0..15).collect::<Vec<_>>(), "data": to_b58(&instruction)}]
        }},
        "meta": {"innerInstructions": [{"index": 0, "instructions": [
            checked(8, 2, 9, 200), checked(10, 3, 11, 180), checked(12, 4, 13, 160)
        ]}]}
    })).unwrap();

    let hops = decode(&tx);
    assert_eq!(hops.len(), 2);
    assert_eq!(hops[0].instruction_path, hops[1].instruction_path);
    assert_eq!((hops[0].event_ordinal, hops[1].event_ordinal), (0, 1));
    assert_eq!(
        (hops[0].pool_pubkey.as_str(), hops[1].pool_pubkey.as_str()),
        ("pool-one", "pool-two")
    );
    assert_eq!(hops[0].raw_amount_out, 180);
    assert_eq!(hops[1].raw_amount_in, 180);
    assert_eq!(hops[1].token_x_mint, "mint-out");
}

fn synthetic_orca_tx(program: &str, raw: &[u8]) -> RpcTransaction {
    serde_json::from_value(json!({
        "slot": 78, "blockTime": 2345,
        "transaction": {"signatures": ["orca-synthetic"], "message": {
            "accountKeys": ["router-program", program, SPL_TOKEN_PROGRAM_ID],
            "instructions": [{"programIdIndex": 0, "accounts": [], "data": "1", "stackHeight": 1}]
        }},
        "meta": {"innerInstructions": [{"index": 0, "instructions": [
            {"programIdIndex": 1, "accounts": [2], "data": bs58::encode(raw).into_string(), "stackHeight": 2}
        ]}]}
    }))
    .unwrap()
}

#[test]
fn wavebreak_known_non_swap_opcodes_are_suppressed_and_unknowns_recorded() {
    let wavebreak = fixture(include_str!("fixtures/orca_wavebreak.json"));
    let decoded = decode_trade_transaction(&wavebreak.transaction.signatures[0], &wavebreak);
    assert!(decoded.unknown_variants.is_empty());

    for opcode in [0x00, 0x0c, 0x20, 0x3f] {
        let tx = synthetic_orca_tx(WAVEBREAK, &[opcode, 0xaa, 0xbb]);
        let out = decode_trade_transaction("orca-synthetic", &tx);
        assert!(out.swaps.is_empty());
        assert!(out.unknown_variants.is_empty(), "opcode {opcode:#x}");
    }

    let unknown = vec![0x40, 0xde, 0xad, 0xbe, 0xef, 0x01, 0x02, 0x03, 0x04, 0xaa];
    let tx = synthetic_orca_tx(WAVEBREAK, &unknown);
    let out = decode_trade_transaction("orca-synthetic", &tx);
    assert!(out.swaps.is_empty());
    assert_eq!(out.unknown_variants.len(), 1);
    let record = &out.unknown_variants[0];
    assert_eq!(record.signature, "orca-synthetic");
    assert_eq!(record.instruction_path, "0.0");
    assert_eq!(record.discriminator_hex, "40deadbeef010203");
    assert_eq!(record.slot, 78);
    assert_eq!(record.block_time, Some(2345));
    assert_eq!(record.raw_b64, STANDARD.encode(&unknown));
}

#[test]
fn unknown_variants_recorded_only_for_unrecognized_orca_instructions() {
    let whirlpool = fixture(include_str!("fixtures/orca_whirlpool.json"));
    let decoded = decode_trade_transaction(&whirlpool.transaction.signatures[0], &whirlpool);
    assert_eq!(decoded.swaps.len(), 2);
    assert!(decoded.unknown_variants.is_empty());

    let positions = fixture(include_str!("fixtures/orca_immutable_position.json"));
    let decoded = decode_trade_transaction(&positions.transaction.signatures[0], &positions);
    assert!(decoded.swaps.is_empty());
    assert!(decoded.unknown_variants.is_empty());

    let unknown = vec![0xde, 0xad, 0xbe, 0xef, 0x01, 0x02, 0x03, 0x04, 0xaa, 0xbb];
    let tx: RpcTransaction = serde_json::from_value(json!({
        "slot": 77, "blockTime": 1234,
        "transaction": {"signatures": ["orca-unknown"], "message": {
            "accountKeys": ["router-program", WHIRLPOOL, SPL_TOKEN_PROGRAM_ID],
            "instructions": [{"programIdIndex": 0, "accounts": [], "data": "1", "stackHeight": 1}]
        }},
        "meta": {"innerInstructions": [{"index": 0, "instructions": [
            {"programIdIndex": 1, "accounts": [2], "data": bs58::encode(&unknown).into_string(), "stackHeight": 2}
        ]}]}
    })).unwrap();
    let out = decode_trade_transaction("orca-unknown", &tx);
    assert!(out.swaps.is_empty());
    assert_eq!(out.unknown_variants.len(), 1);
    let record = &out.unknown_variants[0];
    assert_eq!(record.signature, "orca-unknown");
    assert_eq!(record.instruction_path, "0.0");
    assert_eq!(record.discriminator_hex, "deadbeef01020304");
    assert_eq!(record.slot, 77);
    assert_eq!(record.block_time, Some(1234));
    assert_eq!(record.raw_b64, STANDARD.encode(&unknown));
}
