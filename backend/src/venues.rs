use crate::decoder::{damm_v1, damm_v2, dbc, dlmm, dlmm_pro};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{collections::HashMap, sync::LazyLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Meteora,
    Orca,
    Raydium,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradingProgram {
    pub id: &'static str,
    pub label: &'static str,
    pub protocol: Protocol,
    pub program_id: &'static str,
}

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
    Venue(&'static TradingProgram),
}

impl Market {
    pub fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Meteora => "meteora",
            Self::Orca => "orca",
            Self::Raydium => "raydium",
            Self::Venue(program) => program.id,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Solana Mainnet · All Markets",
            Self::Meteora => crate::analytics::VENUE_LABEL,
            Self::Orca => "Solana Mainnet · Orca",
            Self::Raydium => "Solana Mainnet · Raydium",
            Self::Venue(program) => program.label,
        }
    }

    pub fn includes(self, venue: &str) -> bool {
        let protocol = match self {
            Self::All => return true,
            Self::Meteora => Protocol::Meteora,
            Self::Orca => Protocol::Orca,
            Self::Raydium => Protocol::Raydium,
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
