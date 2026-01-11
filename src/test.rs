use petgraph::graph::{Graph, NodeIndex};
use petgraph::Undirected;
use reqwest;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::error::Error;

const THEGRAPH_API_KEY: &str = "61b9c0d883191077b7591ef3c607b949";
const UNISWAP_V3_BASE__QUERY_URL: &str = "https://gateway.thegraph.com/api/61b9c0d883191077b7591ef3c607b949/subgraphs/id/HMuAwufqZ1YCRmzL2SfHTVkzZovC9VL2UAKhjvRqKiR1";
const UNISWAP_V4_BASE__QUERY_URL: &str = "https://gateway.thegraph.com/api/61b9c0d883191077b7591ef3c607b949/subgraphs/id/HNCFA9TyBqpo5qpe6QreQABAA1kV8g46mhkCcicu6v2R";

// GraphQL Response Structures
#[derive(Debug, Deserialize, Serialize)]
struct GraphQLResponse {
    data: Data,
}

#[derive(Debug, Deserialize, Serialize)]
struct Data {
    pools: Vec<Pool>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct Pool {
    id: String,
    token0: Token,
    token1: Token,
    #[serde(rename = "feeTier")]
    fee_tier: String,
    liquidity: String,
    #[serde(rename = "volumeUSD")]
    volume_usd: String,
    #[serde(rename = "txCount")]
    tx_count: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct Token {
    id: String,
    symbol: String,
    name: String,
}

// Node data structure for the graph
#[derive(Debug, Clone)]
struct PoolNode {
    pool_id: String,
    token0: Token,
    token1: Token,
    fee_tier: String,
    liquidity: String,
    volume_usd: String,
    tx_count: String,
}

impl PoolNode {
    fn from_pool(pool: &Pool) -> Self {
        PoolNode {
            pool_id: pool.id.clone(),
            token0: pool.token0.clone(),
            token1: pool.token1.clone(),
            fee_tier: pool.fee_tier.clone(),
            liquidity: pool.liquidity.clone(),
            volume_usd: pool.volume_usd.clone(),
            tx_count: pool.tx_count.clone(),
        }
    }

    fn get_token_ids(&self) -> (String, String) {
        (self.token0.id.clone(), self.token1.id.clone())
    }

    fn has_token(&self, token_id: &str) -> bool {
        self.token0.id == token_id || self.token1.id == token_id
    }
}

// Graph structure for pools
pub struct PoolGraph {
    graph: Graph<PoolNode, (), Undirected>,
    // Token ID -> Vec of NodeIndex that contain this token
    token_to_nodes: HashMap<String, Vec<NodeIndex>>,
    // Pool ID -> NodeIndex for quick lookup
    pool_id_to_node: HashMap<String, NodeIndex>,
}

impl PoolGraph {
    pub fn new() -> Self {
        PoolGraph {
            graph: Graph::new_undirected(),
            token_to_nodes: HashMap::new(),
            pool_id_to_node: HashMap::new(),
        }
    }

    pub fn add_pool(&mut self, pool: Pool) -> NodeIndex {
        let pool_node = PoolNode::from_pool(&pool);
        let node_idx = self.graph.add_node(pool_node.clone());

        // Store pool ID mapping
        self.pool_id_to_node.insert(pool.id.clone(), node_idx);

        // Store token mappings
        let (token0_id, token1_id) = pool_node.get_token_ids();
        
        self.token_to_nodes
            .entry(token0_id)
            .or_insert_with(Vec::new)
            .push(node_idx);
        
        self.token_to_nodes
            .entry(token1_id)
            .or_insert_with(Vec::new)
            .push(node_idx);

        node_idx
    }

    pub fn connect_pools(&mut self) {
        // Iterate through all tokens and connect pools that share them
        for (_token_id, node_indices) in &self.token_to_nodes {
            // Connect all pairs of pools that share this token
            for i in 0..node_indices.len() {
                for j in (i + 1)..node_indices.len() {
                    let node_a = node_indices[i];
                    let node_b = node_indices[j];
                    
                    // Add edge if it doesn't exist
                    if !self.graph.contains_edge(node_a, node_b) {
                        self.graph.add_edge(node_a, node_b, ());
                    }
                }
            }
        }
    }

    pub fn get_graph(&self) -> &Graph<PoolNode, (), Undirected> {
        &self.graph
    }

    pub fn get_node_by_pool_id(&self, pool_id: &str) -> Option<NodeIndex> {
        self.pool_id_to_node.get(pool_id).copied()
    }

    pub fn get_pools_with_token(&self, token_id: &str) -> Option<&Vec<NodeIndex>> {
        self.token_to_nodes.get(token_id)
    }

    pub fn print_stats(&self) {
        println!("\n=== Pool Graph Statistics ===");
        println!("Total pools (nodes): {}", self.graph.node_count());
        println!("Total connections (edges): {}", self.graph.edge_count());
        println!("Unique tokens: {}", self.token_to_nodes.len());
        
        // Find most connected pools
        let mut node_degrees: Vec<(NodeIndex, usize)> = self
            .graph
            .node_indices()
            .map(|idx| (idx, self.graph.neighbors(idx).count()))
            .collect();
        
        node_degrees.sort_by(|a, b| b.1.cmp(&a.1));
        
        println!("\nTop 5 most connected pools:");
        for (idx, degree) in node_degrees.iter().take(5) {
            if let Some(node) = self.graph.node_weight(*idx) {
                println!(
                    "  {} / {} - {} connections",
                    node.token0.symbol, node.token1.symbol, degree
                );
            }
        }

        // Find most common tokens
        let mut token_counts: Vec<(&String, usize)> = self
            .token_to_nodes
            .iter()
            .map(|(token, nodes)| (token, nodes.len()))
            .collect();
        
        token_counts.sort_by(|a, b| b.1.cmp(&a.1));
        
        println!("\nTop 5 most common tokens:");
        for (token_id, count) in token_counts.iter().take(5) {
            // Get token symbol from first pool that contains it
            if let Some(node_indices) = self.token_to_nodes.get(*token_id) {
                if let Some(first_idx) = node_indices.first() {
                    if let Some(node) = self.graph.node_weight(*first_idx) {
                        let symbol = if node.token0.id == **token_id {
                            &node.token0.symbol
                        } else {
                            &node.token1.symbol
                        };
                        println!("  {} - appears in {} pools", symbol, count);
                    }
                }
            }
        }
    }

    pub fn print_sample_paths(&self) {
        println!("\n=== Sample Connection Paths ===");
        
        // Show some example paths
        let nodes: Vec<NodeIndex> = self.graph.node_indices().take(5).collect();
        
        for node_idx in nodes {
            if let Some(node) = self.graph.node_weight(node_idx) {
                println!(
                    "\n{} / {} connects to:",
                    node.token0.symbol, node.token1.symbol
                );
                
                let neighbors: Vec<NodeIndex> = self.graph.neighbors(node_idx).take(3).collect();
                for neighbor_idx in neighbors {
                    if let Some(neighbor) = self.graph.node_weight(neighbor_idx) {
                        println!(
                            "  → {} / {}",
                            neighbor.token0.symbol, neighbor.token1.symbol
                        );
                    }
                }
            }
        }
    }
}

// GraphQL Query
const QUERY: &str = r#"
{
  pools(first: 100, orderBy: liquidity, orderDirection: desc) {
    id
    token0 {
      id
      symbol
      name
    }
    token1 {
      id
      symbol
      name
    }
    feeTier
    liquidity
    volumeUSD
    txCount
  }
}
"#;

async fn fetch_pools_from_base() -> Result<Vec<Pool>, Box<dyn Error>> {
    let client = reqwest::Client::new();
    
    #[derive(Serialize)]
    struct GraphQLRequest<'a> {
        query: &'a str,
    }
    
    let request_body = GraphQLRequest { query: QUERY };
    
    println!("Fetching pools from Base chain...");
    
    // Try V3 endpoint first
    let endpoints = vec![
        ("V3", UNISWAP_V3_BASE__QUERY_URL),
        ("V4", UNISWAP_V4_BASE__QUERY_URL),
    ];
    
    for (version, endpoint) in endpoints {
        println!("Trying Uniswap {} endpoint...", version);
        
        let response = client
            .post(endpoint)
            .header("Authorization", format!("Bearer {}", THEGRAPH_API_KEY))
            .json(&request_body)
            .send()
            .await?;
        
        if !response.status().is_success() {
            println!("HTTP error for {}: {}", version, response.status());
            continue;
        }
        
        let response_text = response.text().await?;
        println!("Raw API response from {}: {}", version, response_text);
        
        // Check if response contains errors
        if response_text.contains("\"errors\"") {
            println!("API returned errors for {}: {}", version, response_text);
            continue;
        }
        
        // Try to parse as GraphQLResponse
        match serde_json::from_str::<GraphQLResponse>(&response_text) {
            Ok(graphql_response) => {
                println!("Successfully fetched {} pools from {}", graphql_response.data.pools.len(), version);
                return Ok(graphql_response.data.pools);
            }
            Err(e) => {
                println!("Failed to parse response from {}: {}", version, e);
                continue;
            }
        }
    }
    
    Err("All endpoints failed. Please check API keys or try again later.".into())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    println!("=== Uniswap V3 Base Chain Pool Graph Builder ===\n");
    
    // Fetch pools
    let pools = fetch_pools_from_base().await?;
    
    // Build graph
    println!("\nBuilding pool graph...");
    let mut pool_graph = PoolGraph::new();
    
    // Add all pools as nodes
    for pool in pools {
        pool_graph.add_pool(pool);
    }
    
    // Connect pools that share tokens
    println!("Connecting pools with shared tokens...");
    pool_graph.connect_pools();
    
    // Print statistics
    pool_graph.print_stats();
    
    // Print sample paths
    pool_graph.print_sample_paths();
    
    println!("\n=== Graph ready for path-finding algorithms ===");
    println!("You can now implement cycle detection, shortest paths, etc.");
    
    Ok(())
}

// Example utility functions for cycle detection (implement these yourself)
#[allow(dead_code)]
impl PoolGraph {
    /// Returns all nodes in the graph
    pub fn get_all_nodes(&self) -> Vec<NodeIndex> {
        self.graph.node_indices().collect()
    }
    
    /// Get neighbors of a node
    pub fn get_neighbors(&self, node: NodeIndex) -> Vec<NodeIndex> {
        self.graph.neighbors(node).collect()
    }
    
    /// Check if two nodes are connected
    pub fn are_connected(&self, node_a: NodeIndex, node_b: NodeIndex) -> bool {
        self.graph.contains_edge(node_a, node_b)
    }
    
    /// Get node data
    pub fn get_node_data(&self, node: NodeIndex) -> Option<&PoolNode> {
        self.graph.node_weight(node)
    }
}




pub async fn populate(&mut self) -> Result<(), Box<dyn Error>> {
    println!("Starting to populate hypergraphs...");
    
    // Group endpoints by chain
    let mut endpoints_by_chain: HashMap<Chain, Vec<&Endpoint>> = HashMap::new();
    for endpoint in &self.endpoints {
        let chain = endpoint.chain();
        endpoints_by_chain.entry(chain).or_insert_with(Vec::new).push(endpoint);
    }
    
    // Process each chain
    for (chain, chain_endpoints) in endpoints_by_chain {
        println!("\nProcessing chain: {:?}", chain);
        
        let mut all_pools = Vec::new();
        
        // Query each endpoint for this chain
        for endpoint in chain_endpoints {
            println!("  Querying endpoint: {:?}", endpoint);
            
            match self.query_endpoint(endpoint).await {
                Ok(mut pools) => {
                    // Set the protocol for each pool based on the endpoint
                    for pool in &mut pools {
                        pool.protocol = endpoint_to_protocol(endpoint);
                    }
                    all_pools.extend(pools);
                    println!("    Successfully fetched {} pools", all_pools.len());
                }
                Err(e) => {
                    println!("    Failed to query endpoint: {}", e);
                }
            }
        }
        
        // Add all tokens and pools to the hypergraph for this chain
        if let Some(hypergraph) = self.hypergraphs.get_mut(&chain) {
            if !all_pools.is_empty() {
                println!("  Adding {} pools to hypergraph for {:?}", all_pools.len(), chain);
                
                // Extract unique tokens from all pools
                let mut tokens = Vec::new();
                let mut token_ids = HashSet::new();
                
                for pool in &all_pools {
                    if !token_ids.contains(&pool.token0.id) {
                        tokens.push(pool.token0.clone());
                        token_ids.insert(pool.token0.id.clone());
                    }
                    if !token_ids.contains(&pool.token1.id) {
                        tokens.push(pool.token1.clone());
                        token_ids.insert(pool.token1.id.clone());
                    }
                }
                
                println!("  Found {} unique tokens", tokens.len());
                
                // Add all tokens as nodes
                hypergraph.add_tokens(tokens);
                
                // Connect tokens via pools
                hypergraph.connect_tokens(all_pools);
                
                println!("  Hypergraph now has {} tokens and {} connections", 
                         hypergraph.graph.node_count(), hypergraph.graph.edge_count());
            }
        }
    }
    
    println!("\nPopulation complete!");
    Ok(())
}