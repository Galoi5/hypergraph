use crate::utils::models::{Chain, PancakeSwapVersion, UniswapVersion};
use crate::utils::queries::*;

const THEGRAPH_BASE_URL: &str = "https://gateway.thegraph.com/api";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Endpoint {
    Uniswap(Chain, UniswapVersion), //Chain and version for multichain support
    PancakeSwap(Chain, PancakeSwapVersion), //Chain and version for multichain support
    Aerodrome,                      //Only Base for now
    Raydium,                        //Only Solana for now
}

pub fn all_endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::Uniswap(Chain::Base, UniswapVersion::V3),
        Endpoint::Uniswap(Chain::Base, UniswapVersion::V4),
        Endpoint::PancakeSwap(Chain::Base, PancakeSwapVersion::V2),
        Endpoint::PancakeSwap(Chain::Base, PancakeSwapVersion::V3),
        Endpoint::Aerodrome,
        Endpoint::Raydium,
    ]
}

pub fn unique_chains(endpoints: Vec<Endpoint>) -> Vec<Chain> {
    endpoints
        .iter()
        .map(|endpoint| endpoint.chain())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect()
}

impl Endpoint {
    fn match_url(&self) -> String {
        match self {
            Endpoint::Uniswap(Chain::Base, UniswapVersion::V3) => {
                "subgraphs/id/HMuAwufqZ1YCRmzL2SfHTVkzZovC9VL2UAKhjvRqKiR1".to_string()
            }
            Endpoint::Uniswap(Chain::Base, UniswapVersion::V4) => {
                "subgraphs/id/HNCFA9TyBqpo5qpe6QreQABAA1kV8g46mhkCcicu6v2R".to_string()
            }
            Endpoint::Aerodrome => {
                "subgraphs/id/GENunSHWLBXm59mBSgPzQ8metBEp9YDfdqwFr91Av1UM".to_string()
            }
            _ => "".to_string(), // TODO: Add other endpoints
        }
    }

    pub fn url(&self, api_key: &str) -> String {
        format!("{}/{}/{}", THEGRAPH_BASE_URL, api_key, self.match_url())
    }

    pub fn chain(&self) -> Chain {
        match self {
            Endpoint::Uniswap(chain, _) => *chain,
            Endpoint::PancakeSwap(chain, _) => *chain,
            Endpoint::Aerodrome => Chain::Base,
            Endpoint::Raydium => Chain::Solana,
        }
    }

    pub fn populate_query(&self) -> String {
        match self {
            Endpoint::Uniswap(Chain::Base, UniswapVersion::V3) => UNISWAP_V3_POPULATE_QUERY.to_string(),
            Endpoint::Uniswap(Chain::Base, UniswapVersion::V4) => UNISWAP_V4_POPULATE_QUERY.to_string(),
            Endpoint::Aerodrome => AERODROME_POPULATE_QUERY.to_string(),
            _ => "".to_string(), // TODO: Add other endpoints
        }
    }
}
