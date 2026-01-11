use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    pub id: String,
    pub symbol: String,
    pub name: String,
    pub decimals: u64, // decimals of the token (API returns as string)
}

impl Token {
    pub fn new(id: String, symbol: String, name: String, decimals: String) -> Self {
        Self {
            id,
            symbol,
            name,
            decimals: decimals.parse().unwrap(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pool {
    pub id: String,
    #[serde(rename = "feeTier")]
    pub fee_tier: u64, // in basis points (API returns as string)
    pub token0: Token,
    pub token1: Token,
    // Protocol is not provided by the API, we'll set it based on the endpoint
    #[serde(skip)]
    pub protocol: Protocol,
}

impl Pool {
    pub fn new(
        id: String,
        fee_tier: String,
        token0: Token,
        token1: Token,
        protocol: Protocol,
    ) -> Self {
        Self {
            id,
            fee_tier: fee_tier.parse().unwrap(),
            token0,
            token1,
            protocol,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Chain {
    Base,
    Solana,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum Protocol {
    #[default]
    Aerodrome,
    Uniswap(UniswapVersion),
    PancakeSwap(PancakeSwapVersion),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UniswapVersion {
    V2,
    V3,
    V4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PancakeSwapVersion {
    V2,
    V3,
}
