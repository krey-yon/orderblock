use orderblock_backend::decoder::{
    decode_trade_transaction,
    dlmm::{DecodedSwapEvent, RpcTransaction},
};
use serde::Deserialize;

const USDC: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
const WSOL: &str = "So11111111111111111111111111111111111111112";
const USDT: &str = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";

struct ExpectedSwap {
    pool: &'static str,
    amount_in: u64,
    amount_out: u64,
    swap_for_y: bool,
    mint_in: &'static str,
    mint_out: &'static str,
}

struct ReplayFixture {
    venue: &'static str,
    json: &'static str,
    expected: &'static [ExpectedSwap],
}

const FIXTURES: &[ReplayFixture] = &[
    ReplayFixture {
        venue: "byreal",
        json: include_str!("fixtures/dex_replay/byreal.json"),
        expected: &[ExpectedSwap {
            pool: "9GTj99g9tbz9U6UYDsX6YeRTgUnkYG6GTnHv3qLa5aXq",
            amount_in: 12_579_035,
            amount_out: 724_814,
            swap_for_y: true,
            mint_in: WSOL,
            mint_out: USDC,
        }],
    },
    ReplayFixture {
        venue: "defituna",
        json: include_str!("fixtures/dex_replay/defituna.json"),
        expected: &[ExpectedSwap {
            pool: "7VuKeevbvbQQcxz6N4SNLmuq6PYy4AcGQRDssoqo4t65",
            amount_in: 25_384,
            amount_out: 440_407,
            swap_for_y: false,
            mint_in: USDC,
            mint_out: WSOL,
        }],
    },
    ReplayFixture {
        venue: "dexlab",
        json: include_str!("fixtures/dex_replay/dexlab.json"),
        expected: &[ExpectedSwap {
            pool: "5fm9pSAYRG3aXH3ttYsNMycU8svnJRBMWh6eZSMTQZRf",
            amount_in: 2_917_316,
            amount_out: 959_343_407_674,
            swap_for_y: true,
            mint_in: WSOL,
            mint_out: "DNjxZHEuf6iTSDvic4PDi7oE6UJzmxL616axKfhzw1mD",
        }],
    },
    ReplayFixture {
        venue: "fluxbeam",
        json: include_str!("fixtures/dex_replay/fluxbeam.json"),
        expected: &[
            ExpectedSwap {
                pool: "DWkp2RNADFaz8kmEssLgcoJCm29eEbxJShNoU1f1uUnC",
                amount_in: 90_048_252_242,
                amount_out: 597_907_675,
                swap_for_y: true,
                mint_in: "Hax9LTgsQkze1YFychnBLtFH8gYbQKtKfWKKg2SP6gdD",
                mint_out: "iSoLdL1Nqqo94A51EXr5iuBiUtHMAnxHJKaToGKphLq",
            },
            ExpectedSwap {
                pool: "4CQEpFZ9NxPiGVArwEpMWCNHBqRomHMgCaUpN5YmwFXT",
                amount_in: 573_991_368,
                amount_out: 137_363_965,
                swap_for_y: true,
                mint_in: "iSoLdL1Nqqo94A51EXr5iuBiUtHMAnxHJKaToGKphLq",
                mint_out: "SHARKSYJjqaNyxVfrpnBN9pjgkhwDhatnMyicWPnr1s",
            },
        ],
    },
    ReplayFixture {
        venue: "hadron",
        json: include_str!("fixtures/dex_replay/hadron.json"),
        expected: &[
            ExpectedSwap {
                pool: "GPHRA3MJGT4ERmsq3sgt9Mcf3WVdG81oJia7yuLZ6ixU",
                amount_in: 18_150_794,
                amount_out: 18_159_278,
                swap_for_y: false,
                mint_in: USDC,
                mint_out: USDT,
            },
            ExpectedSwap {
                pool: "GPHRA3MJGT4ERmsq3sgt9Mcf3WVdG81oJia7yuLZ6ixU",
                amount_in: 11_926_371,
                amount_out: 11_920_178,
                swap_for_y: true,
                mint_in: USDT,
                mint_out: USDC,
            },
            ExpectedSwap {
                pool: "GPHRA3MJGT4ERmsq3sgt9Mcf3WVdG81oJia7yuLZ6ixU",
                amount_in: 4_440,
                amount_out: 4_442,
                swap_for_y: false,
                mint_in: USDC,
                mint_out: USDT,
            },
        ],
    },
    ReplayFixture {
        venue: "humidifi",
        json: include_str!("fixtures/dex_replay/humidifi.json"),
        expected: &[ExpectedSwap {
            pool: "8sKQHfjNhvmAw94PhfvfMcytmqW6jmxvwieYyzXCCPu",
            amount_in: 440_559_000,
            amount_out: 7_645_179_134,
            swap_for_y: false,
            mint_in: USDC,
            mint_out: WSOL,
        }],
    },
    ReplayFixture {
        venue: "juplend",
        json: include_str!("fixtures/dex_replay/juplend_amm.json"),
        expected: &[ExpectedSwap {
            pool: "Etb72AHGeCAcD72s3PVtzdQGnkYNd2ny4ULb6YgKi58",
            amount_in: 12_375_000,
            amount_out: 9_408_417,
            swap_for_y: true,
            mint_in: WSOL,
            mint_out: "J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn",
        }],
    },
    ReplayFixture {
        venue: "manifest",
        json: include_str!("fixtures/dex_replay/manifest.json"),
        expected: &[ExpectedSwap {
            pool: "E1XDrrALLZJuzicaw7xBfQeSsFCWsZ6tY3dthWuB7GiU",
            amount_in: 293_089_167,
            amount_out: 293_122_869,
            swap_for_y: false,
            mint_in: USDC,
            mint_out: "CASHx9KJUStyftLFWGvEVf59SGeG9sh5FfcnZMVPCASH",
        }],
    },
    ReplayFixture {
        venue: "metadao",
        json: include_str!("fixtures/dex_replay/metadao.json"),
        expected: &[ExpectedSwap {
            pool: "s45fTDhkzKPMFbNmUXA3bJNdF92z5cbVvHdY8LpznWQ",
            amount_in: 411_000_320,
            amount_out: 5_567_401_945,
            swap_for_y: false,
            mint_in: USDC,
            mint_out: "omfgRBnxHsNJh6YeGbGAmWenNkenzsXyBXm3WDhmeta",
        }],
    },
    ReplayFixture {
        venue: "omnipair",
        json: include_str!("fixtures/dex_replay/omnipair.json"),
        expected: &[ExpectedSwap {
            pool: "Cp2nGCWWfqkUmPR3pPKoR376Fti8wuYRFrSWJZq1a9SA",
            amount_in: 9_980_000,
            amount_out: 4_959_398,
            swap_for_y: true,
            mint_in: USDC,
            mint_out: "METAwkXcqyXKy1AtsSgJ8JiUHwGCafnZL38n3vYmeta",
        }],
    },
    ReplayFixture {
        venue: "pancakeswap",
        json: include_str!("fixtures/dex_replay/pancakeswap.json"),
        expected: &[ExpectedSwap {
            pool: "5YPxToTobawvkbn5rkWKYDhZqHf5v6LAtRLNPGiq6U2A",
            amount_in: 179_047,
            amount_out: 4_274_087,
            swap_for_y: true,
            mint_in: WSOL,
            mint_out: "pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn",
        }],
    },
    ReplayFixture {
        venue: "pumpswap",
        json: include_str!("fixtures/dex_replay/pump.fun_amm.json"),
        expected: &[ExpectedSwap {
            pool: "33cdqazGpzUgzaMJU5EuxL3Nkq5cwXZoMajs8uNa4A4S",
            amount_in: 2_458_651,
            amount_out: 4_753_410_248,
            swap_for_y: false,
            mint_in: WSOL,
            mint_out: "ASP97WxYZyhYGZue1YaZ3v2fcnGNu9h6G2pHPnsXpump",
        }],
    },
    ReplayFixture {
        venue: "saros_dlmm",
        json: include_str!("fixtures/dex_replay/saros_dlmm.json"),
        expected: &[ExpectedSwap {
            pool: "8yrUdy1XufCuupHgbpptcer1npNkQDVh95sLnc67CfR2",
            amount_in: 1_718_314,
            amount_out: 1_720_007,
            swap_for_y: false,
            mint_in: USDC,
            mint_out: "USD1ttGY1N17NEEHLmELoaybftRBUSErhqYiQzvEmuB",
        }],
    },
    ReplayFixture {
        venue: "saros_amm",
        json: include_str!("fixtures/dex_replay/saros.json"),
        expected: &[ExpectedSwap {
            pool: "Djxfn7zWFxFqYgwesXfq8BeAirfXwfhQmNcCousXh7G7",
            amount_in: 6_149_693,
            amount_out: 354_194,
            swap_for_y: true,
            mint_in: WSOL,
            mint_out: USDC,
        }],
    },
    ReplayFixture {
        venue: "zerofi",
        json: include_str!("fixtures/dex_replay/zerofi.json"),
        expected: &[ExpectedSwap {
            pool: "BwNJma5cJzn9jobrsc4d7UuWHekjai1B7oUdRzRnVqAM",
            amount_in: 375_682_276,
            amount_out: 21_652_873,
            swap_for_y: true,
            mint_in: WSOL,
            mint_out: USDC,
        }],
    },
];

#[derive(Deserialize)]
struct HadronTradeReference {
    tx_hash: String,
    kind: String,
    from_token_address: String,
    to_token_address: String,
    from_token_amount: String,
    to_token_amount: String,
}

fn decimal_to_raw(amount: &str, decimals: u32) -> u64 {
    let (whole, fraction) = amount.split_once('.').unwrap_or((amount, ""));
    let scale = 10_u64.pow(decimals);
    let fractional = format!("{fraction:0<width$}", width = decimals as usize);
    whole.parse::<u64>().unwrap() * scale
        + fractional
            .get(..decimals as usize)
            .unwrap_or(&fractional)
            .parse::<u64>()
            .unwrap_or(0)
}

fn fixture_txs(fixture: &ReplayFixture) -> Vec<RpcTransaction> {
    serde_json::from_str(fixture.json).expect("fixture JSON")
}

#[test]
fn replays_finalized_swaps_for_all_added_venues() {
    assert_eq!(FIXTURES.len(), 15);
    for fixture in FIXTURES {
        let txs = fixture_txs(fixture);
        let mut actual: Vec<DecodedSwapEvent> = Vec::new();
        for tx in &txs {
            let signature = tx.transaction.signatures[0].as_str();
            let output = decode_trade_transaction(signature, tx);
            actual.extend(
                output
                    .swaps
                    .into_iter()
                    .filter(|swap| swap.venue == fixture.venue),
            );
        }
        assert_eq!(actual.len(), fixture.expected.len(), "{}", fixture.venue);
        for (swap, expected) in actual.iter().zip(fixture.expected) {
            assert_eq!(swap.pool_pubkey, expected.pool, "{}", fixture.venue);
            assert_eq!(swap.raw_amount_in, expected.amount_in, "{}", fixture.venue);
            assert_eq!(
                swap.raw_amount_out, expected.amount_out,
                "{}",
                fixture.venue
            );
            assert_eq!(swap.swap_for_y, expected.swap_for_y, "{}", fixture.venue);
            assert_eq!(swap.mint_in, expected.mint_in, "{}", fixture.venue);
            assert_eq!(swap.mint_out, expected.mint_out, "{}", fixture.venue);
        }
    }
}

#[test]
fn ignores_failed_replay_transactions() {
    for fixture in FIXTURES {
        for mut tx in fixture_txs(fixture) {
            tx.meta.as_mut().expect("sample metadata").err =
                Some(serde_json::json!({"InstructionError": [0, "Custom"]}));
            let signature = tx.transaction.signatures[0].as_str();
            let swaps = decode_trade_transaction(signature, &tx).swaps;
            assert!(
                swaps.is_empty(),
                "failed {} transaction emitted a swap",
                fixture.venue
            );
        }
    }
}

#[test]
fn hadron_replay_matches_independent_trade_record() {
    let trade: HadronTradeReference = serde_json::from_str(include_str!(
        "fixtures/dex_replay/hadron_trade_reference.json"
    ))
    .expect("Hadron reference record");
    assert_eq!(trade.kind, "buy");

    let mut matched = false;
    for tx in fixture_txs(&FIXTURES[4]) {
        let signature = tx.transaction.signatures[0].as_str();
        let swaps = decode_trade_transaction(signature, &tx).swaps;
        for swap in swaps
            .iter()
            .filter(|swap| swap.venue == "hadron" && swap.signature == trade.tx_hash)
        {
            assert_eq!(swap.mint_in, trade.from_token_address);
            assert_eq!(swap.mint_out, trade.to_token_address);
            assert_eq!(
                swap.raw_amount_in,
                decimal_to_raw(&trade.from_token_amount, 6)
            );
            assert_eq!(
                swap.raw_amount_out,
                decimal_to_raw(&trade.to_token_amount, 6)
            );
            assert!(!swap.swap_for_y);
            matched = true;
        }
    }
    assert!(matched, "Hadron reference signature was not replayed");
}
