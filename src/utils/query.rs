// GraphQL Query
use reqwest;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::error::Error;

use crate::utils::models::{Pool, Chain, Token, Protocol};
use crate::utils::endpoints::{Endpoint, unique_chains};
use crate::utils::graph::HyperGraph;

// GraphQL Response Structures
#[derive(Debug, Deserialize, Serialize)]
struct GraphQLResponse {
    data: Data,
}

#[derive(Debug, Deserialize, Serialize)]
struct Data {
    pools: Vec<ApiPool>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct ApiPool {
    id: String,
    token0: ApiToken,
    token1: ApiToken,
    #[serde(rename = "feeTier")]
    fee_tier: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct ApiToken {
    id: String,
    symbol: String,
    name: String,
    decimals: String,
}

pub struct QueryEngine {
    pub client: reqwest::Client,
    pub api_key: String,
    pub endpoints: Vec<Endpoint>, // endpoints to query
    pub hypergraphs: HashMap<Chain, HyperGraph>, // one hypergraph per chain
}

impl QueryEngine {
    pub fn init(api_key: String, endpoints: Vec<Endpoint>) -> Self {
        // Create a HashMap to ensure only one hypergraph per chain
        let mut hypergraphs = HashMap::new();
        
        // Extract unique chains from endpoints
        let unique_chains: Vec<Chain> = unique_chains(endpoints.clone());
        
        // Create one hypergraph per unique chain
        for chain in unique_chains {
            hypergraphs.insert(chain, HyperGraph::new(chain));
        }
        
        QueryEngine {
            client: reqwest::Client::new(),
            api_key,
            endpoints,
            hypergraphs,
        }
    }
    pub fn update(self, _pools: Vec<Pool>) {}
}

impl QueryEngine {
    pub async fn query_endpoint(&self, endpoint: &Endpoint) -> Result<Vec<Pool>, Box<dyn Error>> {
        let url = endpoint.url(&self.api_key);
        let query = endpoint.populate_query();
        
        #[derive(Serialize)]
        struct GraphQLRequest<'a> {
            query: &'a str,
        }
        
        let request_body = GraphQLRequest { query: &query };
        
        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&request_body)
            .send()
            .await?;
        
        if !response.status().is_success() {
            return Err(format!("HTTP error: {}", response.status()).into());
        }
        
        let response_text = response.text().await?;
        
        // Check if response contains errors
        if response_text.contains("\"errors\"") {
            return Err(format!("API returned errors: {}", response_text).into());
        }
        
        // Parse the response
        let graphql_response: GraphQLResponse = serde_json::from_str(&response_text)?;
        
        // Convert API pools to our Pool models
        let pools: Result<Vec<Pool>, _> = graphql_response.data.pools
            .into_iter()
            .map(|api_pool| {
                let token0 = Token::new(
                    api_pool.token0.id,
                    api_pool.token0.symbol,
                    api_pool.token0.name,
                    api_pool.token0.decimals,
                );
                let token1 = Token::new(
                    api_pool.token1.id,
                    api_pool.token1.symbol,
                    api_pool.token1.name,
                    api_pool.token1.decimals,
                );
                
                Ok(Pool {
                    id: api_pool.id,
                    fee_tier: api_pool.fee_tier.parse()?,
                    token0,
                    token1,
                    protocol: Protocol::default(), // Will be set by caller
                })
            })
            .collect();
        
        pools
    }
}

fn endpoint_to_protocol(endpoint: &Endpoint) -> Protocol {
    match endpoint {
        Endpoint::Uniswap(_, version) => Protocol::Uniswap(*version),
        Endpoint::PancakeSwap(_, version) => Protocol::PancakeSwap(*version),
        Endpoint::Aerodrome => Protocol::Aerodrome,
        Endpoint::Raydium => Protocol::Aerodrome, // Default fallback
    }
}
