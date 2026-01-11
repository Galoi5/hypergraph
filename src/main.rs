mod utils;

use crate::utils::endpoints::{Endpoint, all_endpoints};
use crate::utils::graph::HyperGraph;
use crate::utils::models::Protocol;
use crate::utils::query::QueryEngine;
use petgraph::prelude::NodeIndex;

fn endpoint_to_protocol(endpoint: &Endpoint) -> Protocol {
    match endpoint {
        Endpoint::Uniswap(_, version) => Protocol::Uniswap(*version),
        Endpoint::PancakeSwap(_, version) => Protocol::PancakeSwap(*version),
        Endpoint::Aerodrome => Protocol::Aerodrome,
        Endpoint::Raydium => Protocol::Aerodrome, // Default fallback
    }
}

fn format_cycle_with_tokens(hypergraph: &HyperGraph, cycle: &[NodeIndex]) -> String {
    let mut formatted = String::new();

    for (i, &node_index) in cycle.iter().enumerate() {
        if let Some(node) = hypergraph.graph.node_weight(node_index) {
            if i > 0 {
                formatted.push_str(" -> ");
            }
            formatted.push_str(&node.token.symbol);
        }
    }

    formatted
}

fn format_cycle_pools(hypergraph: &HyperGraph, cycle: &[NodeIndex]) -> String {
    let pools = hypergraph.get_cycle_pools(cycle);
    let mut formatted = String::new();

    for (i, pool) in pools.iter().enumerate() {
        if i > 0 {
            formatted.push_str(", ");
        }
        formatted.push_str(&format!("{}/{}", pool.token0.symbol, pool.token1.symbol));
    }

    formatted
}

#[tokio::main]
async fn main() {
    let api_key = std::env::var("THEGRAPH_API_KEY")
        .expect("THEGRAPH_API_KEY environment variable must be set");
    let mut query_engine = QueryEngine::init(api_key, all_endpoints());

    // Get all pools first, then populate hypergraphs
    let mut pools_by_chain: std::collections::HashMap<_, Vec<_>> = std::collections::HashMap::new();

    // Query each endpoint
    for endpoint in &query_engine.endpoints {
        match query_engine.query_endpoint(endpoint).await {
            Ok(mut pools) => {
                // Set the protocol for each pool based on the endpoint
                for pool in &mut pools {
                    pool.protocol = endpoint_to_protocol(endpoint);
                }
                let chain = endpoint.chain();
                pools_by_chain
                    .entry(chain)
                    .or_insert_with(Vec::new)
                    .extend(pools);
            }
            Err(_) => {
                // Silently ignore failed endpoints
            }
        }
    }

    // Populate each hypergraph with pools
    for (chain, pools) in pools_by_chain {
        if let Some(hypergraph) = query_engine.hypergraphs.get_mut(&chain) {
            if !pools.is_empty() {
                hypergraph.populate(pools).await.unwrap();
            }
        }
    }

    // USDC token ID on Base chain
    let usdc_token_id = "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913"; // USDC on Base
    let cbbtc_token_id = "0xcbb7c0000ab88b473b1f5afd9ef808440eed33bf"; // cbBTC on Base
    let weth_token_id = "0x4200000000000000000000000000000000000006"; // WETH on Base

    // Find cycles of length 3 (triangles) starting from USDC
    for (chain, hypergraph) in &query_engine.hypergraphs {
        // Skip chains with no data
        if hypergraph.graph.node_count() == 0 {
            continue;
        }

        // Physical test for USDC -> cbBTC -> WETH -> USDC triangle
        println!("=== Physical Test: USDC -> cbBTC -> WETH -> USDC Triangle ===");

        if let (Some(usdc_node), Some(cbbtc_node), Some(weth_node)) = (
            hypergraph.token_id_to_node.get(usdc_token_id),
            hypergraph.token_id_to_node.get(cbbtc_token_id),
            hypergraph.token_id_to_node.get(weth_token_id),
        ) {
            println!("✓ Found all three nodes:");
            println!("  USDC node: {:?}", usdc_node);
            println!("  cbBTC node: {:?}", cbbtc_node);
            println!("  WETH node: {:?}", weth_node);

            // Check each connection
            let usdc_cbbtc_exists = hypergraph.graph.contains_edge(*usdc_node, *cbbtc_node);
            let cbbtc_weth_exists = hypergraph.graph.contains_edge(*cbbtc_node, *weth_node);
            let weth_usdc_exists = hypergraph.graph.contains_edge(*weth_node, *usdc_node);

            println!("\nConnection checks:");
            println!(
                "  USDC ↔ cbBTC: {}",
                if usdc_cbbtc_exists {
                    "✓ EXISTS"
                } else {
                    "✗ MISSING"
                }
            );
            println!(
                "  cbBTC ↔ WETH: {}",
                if cbbtc_weth_exists {
                    "✓ EXISTS"
                } else {
                    "✗ MISSING"
                }
            );
            println!(
                "  WETH ↔ USDC: {}",
                if weth_usdc_exists {
                    "✓ EXISTS"
                } else {
                    "✗ MISSING"
                }
            );

            if usdc_cbbtc_exists && cbbtc_weth_exists && weth_usdc_exists {
                println!("\n🎯 TRIANGLE EXISTS! USDC -> cbBTC -> WETH -> USDC");

                // Manually construct the triangle
                let triangle = vec![*usdc_node, *cbbtc_node, *weth_node, *usdc_node];
                let triangle_str = format_cycle_with_tokens(hypergraph, &triangle);
                println!("  Triangle: {}", triangle_str);
            } else {
                println!("\n Triangle is incomplete - missing connections");
            }
        } else {
            println!("✗ Could not find all required nodes (USDC, cbBTC, WETH)");
        }

        println!("\n=== All Triangles Starting from USDC ===");

        // Test cycles of length 3 (triangles)
        let cycles_3 = hypergraph.find_token_cycles(usdc_token_id, Some(3));

        for (i, cycle) in cycles_3.iter().enumerate() {
            let token_cycle = format_cycle_with_tokens(hypergraph, cycle);
            println!("Triangle {}: {}", i + 1, token_cycle);
        }

        break; // Only test the first chain for now
    }
}
