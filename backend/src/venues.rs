use crate::decoder::{damm_v1, damm_v2, dbc, dlmm, dlmm_pro};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{collections::HashMap, sync::LazyLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Meteora,
    Orca,
    Raydium,
    #[serde(rename = "pumpswap")]
    PumpSwap,
    Manifest,
    Byreal,
    Humidifi,
    Zerofi,
    Pancakeswap,
    Metadao,
    Hadron,
    Juplend,
    Omnipair,
    Saros,
    Fluxbeam,
    Dexlab,
    Defituna,
}

pub static ALL_PROTOCOLS: &[Protocol] = &[
    Protocol::Meteora,
    Protocol::Orca,
    Protocol::Raydium,
    Protocol::PumpSwap,
    Protocol::Manifest,
    Protocol::Byreal,
    Protocol::Humidifi,
    Protocol::Zerofi,
    Protocol::Pancakeswap,
    Protocol::Metadao,
    Protocol::Hadron,
    Protocol::Juplend,
    Protocol::Omnipair,
    Protocol::Saros,
    Protocol::Fluxbeam,
    Protocol::Dexlab,
    Protocol::Defituna,
];

impl Protocol {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Meteora => "meteora",
            Self::Orca => "orca",
            Self::Raydium => "raydium",
            Self::PumpSwap => "pumpswap",
            Self::Manifest => "manifest",
            Self::Byreal => "byreal",
            Self::Humidifi => "humidifi",
            Self::Zerofi => "zerofi",
            Self::Pancakeswap => "pancakeswap",
            Self::Metadao => "metadao",
            Self::Hadron => "hadron",
            Self::Juplend => "juplend",
            Self::Omnipair => "omnipair",
            Self::Saros => "saros",
            Self::Fluxbeam => "fluxbeam",
            Self::Dexlab => "dexlab",
            Self::Defituna => "defituna",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Meteora => "Meteora",
            Self::Orca => "Orca",
            Self::Raydium => "Raydium",
            Self::PumpSwap => "PumpSwap",
            Self::Manifest => "Manifest",
            Self::Byreal => "Byreal",
            Self::Humidifi => "HumidiFi",
            Self::Zerofi => "ZeroFi",
            Self::Pancakeswap => "PancakeSwap",
            Self::Metadao => "MetaDAO",
            Self::Hadron => "Hadron",
            Self::Juplend => "Jup Lend",
            Self::Omnipair => "Omnipair",
            Self::Saros => "Saros",
            Self::Fluxbeam => "FluxBeam",
            Self::Dexlab => "Dexlab",
            Self::Defituna => "DefiTuna",
        }
    }
}

pub fn protocol_for_venue(venue: &str) -> Option<Protocol> {
    TRADING_PROGRAMS
        .iter()
        .find(|program| program.id == venue)
        .map(|program| program.protocol)
}

pub fn program_count_for_protocol(protocol: Protocol) -> usize {
    TRADING_PROGRAMS
        .iter()
        .filter(|program| program.protocol == protocol)
        .count()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradingProgram {
    pub id: &'static str,
    pub label: &'static str,
    pub protocol: Protocol,
    pub program_id: &'static str,
}

pub const PUMPSWAP: &str = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA";
pub const WHIRLPOOL: &str = "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc";
pub const WHIRLPOOL_IMMUTABLE: &str = "iwhrLHdsgrvmnwU8GF2FSmyabSMjfHwFGJAX2ufJ3ZN";
pub const ORCA_SWAP_V2: &str = "9W959DqEETiGZocYWCQPaJ6sBmUzgfxXfqGeTEdp3aQP";
pub const ORCA_SWAP_V1: &str = "DjVE6JNiYqPL2QXyCUUh8rNjHrbz9hXHNYt99MQ59qw1";
pub const WAVEBREAK: &str = "waveQX2yP3H1pVU8djGvEHmYg8uamQ84AuyGtpsrXTF";
pub const RAYDIUM_AMM_V4: &str = "675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8";
pub const RAYDIUM_CPMM: &str = "CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C";
pub const RAYDIUM_CLMM: &str = "CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK";
pub const RAYDIUM_LAUNCHLAB: &str = "LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj";
pub const RAYDIUM_STABLE: &str = "5quBtoiQqxF9Jv6KYKctB59NT3gtJD2Y65kdnB1Uev3h";

pub static TRADING_PROGRAMS: &[TradingProgram] = &[
    TradingProgram {
        id: "dlmm",
        label: "DLMM",
        protocol: Protocol::Meteora,
        program_id: dlmm::DLMM_PROGRAM_ID,
    },
    TradingProgram {
        id: "damm_v2",
        label: "DAMM v2",
        protocol: Protocol::Meteora,
        program_id: damm_v2::DAMM_V2_PROGRAM_ID,
    },
    TradingProgram {
        id: "dlmm_pro",
        label: "DLMM Pro",
        protocol: Protocol::Meteora,
        program_id: dlmm_pro::DLMM_PRO_PROGRAM_ID,
    },
    TradingProgram {
        id: "damm_v1",
        label: "DAMM v1",
        protocol: Protocol::Meteora,
        program_id: damm_v1::DAMM_V1_PROGRAM_ID,
    },
    TradingProgram {
        id: "dbc",
        label: "DBC",
        protocol: Protocol::Meteora,
        program_id: dbc::DBC_PROGRAM_ID,
    },
    TradingProgram {
        id: "orca_whirlpool",
        label: "Whirlpools",
        protocol: Protocol::Orca,
        program_id: WHIRLPOOL,
    },
    TradingProgram {
        id: "orca_whirlpool_immutable",
        label: "Immutable Whirlpools",
        protocol: Protocol::Orca,
        program_id: WHIRLPOOL_IMMUTABLE,
    },
    TradingProgram {
        id: "orca_swap_v2",
        label: "Token Swap V2",
        protocol: Protocol::Orca,
        program_id: ORCA_SWAP_V2,
    },
    TradingProgram {
        id: "orca_swap_v1",
        label: "Token Swap V1",
        protocol: Protocol::Orca,
        program_id: ORCA_SWAP_V1,
    },
    TradingProgram {
        id: "orca_wavebreak",
        label: "Wavebreak",
        protocol: Protocol::Orca,
        program_id: WAVEBREAK,
    },
    TradingProgram {
        id: "raydium_amm_v4",
        label: "AMM v4",
        protocol: Protocol::Raydium,
        program_id: RAYDIUM_AMM_V4,
    },
    TradingProgram {
        id: "raydium_cpmm",
        label: "CPMM",
        protocol: Protocol::Raydium,
        program_id: RAYDIUM_CPMM,
    },
    TradingProgram {
        id: "raydium_clmm",
        label: "CLMM",
        protocol: Protocol::Raydium,
        program_id: RAYDIUM_CLMM,
    },
    TradingProgram {
        id: "raydium_launchlab",
        label: "LaunchLab",
        protocol: Protocol::Raydium,
        program_id: RAYDIUM_LAUNCHLAB,
    },
    TradingProgram {
        id: "raydium_stable",
        label: "Stable AMM",
        protocol: Protocol::Raydium,
        program_id: RAYDIUM_STABLE,
    },
    TradingProgram {
        id: "pumpswap",
        label: "PumpSwap",
        protocol: Protocol::PumpSwap,
        program_id: PUMPSWAP,
    },
    TradingProgram {
        id: "manifest",
        label: "Manifest",
        protocol: Protocol::Manifest,
        program_id: "MNFSTqtC93rEfYHB6hF82sKdZpUDFWkViLByLd1k1Ms",
    },
    TradingProgram {
        id: "byreal",
        label: "Byreal",
        protocol: Protocol::Byreal,
        program_id: "REALQqNEomY6cQGZJUGwywTBD2UmDT32rZcNnfxQ5N2",
    },
    TradingProgram {
        id: "humidifi",
        label: "HumidiFi",
        protocol: Protocol::Humidifi,
        program_id: "9H6tua7jkLhdm3w8BvgpTn5LZNU7g4ZynDmCiNN3q6Rp",
    },
    TradingProgram {
        id: "zerofi",
        label: "ZeroFi",
        protocol: Protocol::Zerofi,
        program_id: "ZERor4xhbUycZ6gb9ntrhqscUcZmAbQDjEAtCf4hbZY",
    },
    TradingProgram {
        id: "pancakeswap",
        label: "PancakeSwap",
        protocol: Protocol::Pancakeswap,
        program_id: "HpNfyc2Saw7RKkQd8nEL4khUcuPhQ7WwY1B2qjx8jxFq",
    },
    TradingProgram {
        id: "metadao",
        label: "MetaDAO",
        protocol: Protocol::Metadao,
        program_id: "FUTARELBfJfQ8RDGhg1wdhddq1odMAJUePHFuBYfUxKq",
    },
    TradingProgram {
        id: "hadron",
        label: "Hadron",
        protocol: Protocol::Hadron,
        program_id: "HADRoNbLovyqhCsocfYQYB7QdfCAAinN9HTePvBCVDQ8",
    },
    TradingProgram {
        id: "juplend",
        label: "Jup Lend",
        protocol: Protocol::Juplend,
        program_id: "jupZ4m2GqUCJ5iueMfzQf8khFfH31d4XAQt3RzCT9Vd",
    },
    TradingProgram {
        id: "omnipair",
        label: "Omnipair",
        protocol: Protocol::Omnipair,
        program_id: "omnixgS8fnqHfCcTGKWj6JtKjzpJZ1Y5y9pyFkQDkYE",
    },
    TradingProgram {
        id: "saros_amm",
        label: "Saros",
        protocol: Protocol::Saros,
        program_id: "SSwapUtytfBdBn1b9NUGG6foMVPtcWgpRU32HToDUZr",
    },
    TradingProgram {
        id: "saros_dlmm",
        label: "Saros",
        protocol: Protocol::Saros,
        program_id: "1qbkdrr3z4ryLA7pZykqxvxWPoeifcVKo6ZG9CfkvVE",
    },
    TradingProgram {
        id: "fluxbeam",
        label: "FluxBeam",
        protocol: Protocol::Fluxbeam,
        program_id: "FLUXubRmkEi2q6K3Y9kBPg9248ggaZVsoSFhtJHSrm1X",
    },
    TradingProgram {
        id: "dexlab",
        label: "Dexlab",
        protocol: Protocol::Dexlab,
        program_id: "DSwpgjMvXhtGn6BsbqmacdBZyfLj6jSWf3HJpdJtmg6N",
    },
    TradingProgram {
        id: "defituna",
        label: "DefiTuna",
        protocol: Protocol::Defituna,
        program_id: "fUSioN9YKKSa3CUC2YUc4tPkHJ5Y6XW1yz8y6F7qWz9",
    },
];

static PROGRAMS_BY_ADDRESS: LazyLock<HashMap<&str, &TradingProgram>> = LazyLock::new(|| {
    TRADING_PROGRAMS
        .iter()
        .map(|program| (program.program_id, program))
        .collect()
});

pub fn trading_program(program_id: &str) -> Option<&'static TradingProgram> {
    PROGRAMS_BY_ADDRESS.get(program_id).copied()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Market {
    All,
    #[default]
    Meteora,
    Orca,
    Raydium,
    Saros,
    Venue(&'static TradingProgram),
}

impl Market {
    pub fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Meteora => "meteora",
            Self::Orca => "orca",
            Self::Raydium => "raydium",
            Self::Saros => "saros",
            Self::Venue(program) => program.id,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Solana Mainnet · All Markets",
            Self::Meteora => crate::analytics::VENUE_LABEL,
            Self::Orca => "Solana Mainnet · Orca",
            Self::Raydium => "Solana Mainnet · Raydium",
            Self::Saros => "Saros",
            Self::Venue(program) => program.label,
        }
    }

    pub fn includes(self, venue: &str) -> bool {
        let protocol = match self {
            Self::All => return true,
            Self::Meteora => Protocol::Meteora,
            Self::Orca => Protocol::Orca,
            Self::Raydium => Protocol::Raydium,
            Self::Saros => Protocol::Saros,
            Self::Venue(program) => return program.id == venue,
        };
        TRADING_PROGRAMS
            .iter()
            .any(|program| program.id == venue && program.protocol == protocol)
    }
}

impl Serialize for Market {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for Market {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = String::deserialize(deserializer)?;
        match id.as_str() {
            "all" => Ok(Self::All),
            "meteora" => Ok(Self::Meteora),
            "orca" => Ok(Self::Orca),
            "raydium" => Ok(Self::Raydium),
            "saros" => Ok(Self::Saros),
            _ => TRADING_PROGRAMS
                .iter()
                .find(|program| program.id == id)
                .map(Self::Venue)
                .ok_or_else(|| serde::de::Error::custom("unknown market")),
        }
    }
}

pub fn market_checkpoint_id(cluster: &str) -> String {
    // Changing the supported program set replays the window with the new registry.
    let mut id = cluster.to_owned();
    for program in TRADING_PROGRAMS {
        id.push('/');
        id.push_str(program.id);
    }
    id
}
