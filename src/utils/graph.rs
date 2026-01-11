use crate::utils::models::{Chain, Pool, Token};
use petgraph::{
    graph::{NodeIndex, UnGraph},
    prelude::EdgeIndex,
    visit::EdgeRef,
};
use std::collections::{HashMap, HashSet};
use std::error::Error;

pub struct Node {
    pub token: Token,
}

impl Node {
    pub fn new(token: Token) -> Self {
        Node { token }
    }
}

pub struct Edge {
    pub pools: Vec<Pool>,
}

impl Edge {
    pub fn new(pools: Vec<Pool>) -> Self {
        Edge { pools }
    }
}

pub struct HyperGraph {
    pub chain: Chain,
    pub graph: UnGraph<Node, Edge>,
    pub token_id_to_node: HashMap<String, NodeIndex>,
}

impl HyperGraph {
    pub fn new(chain: Chain) -> Self {
        HyperGraph {
            chain,
            graph: UnGraph::new_undirected(),
            token_id_to_node: HashMap::new(),
        }
    }

    pub fn add_token(&mut self, token: Token) -> NodeIndex {
        let token_id = token.id.clone();
        let node = Node::new(token);
        let node_index = self.graph.add_node(node);
        self.token_id_to_node.insert(token_id, node_index);
        node_index
    }

    pub fn add_tokens(&mut self, tokens: Vec<Token>) {
        for token in tokens {
            self.add_token(token);
        }
    }

    pub fn add_edge(&mut self, node1: NodeIndex, node2: NodeIndex, pools: Vec<Pool>) -> EdgeIndex {
        if !self.graph.contains_edge(node1, node2) {
            self.graph.add_edge(node1, node2, Edge::new(pools.clone()))
        } else {
            let edge_index = self.graph.find_edge(node1, node2).unwrap();
            if let Some(edge) = self.graph.edge_weight_mut(edge_index) {
                edge.pools.extend(pools.clone());
            }
            edge_index
        }
    }

    pub async fn populate(&mut self, pools: Vec<Pool>) -> Result<(), Box<dyn Error>> {
        for pool in pools {
            // Check if both tokens are nodes in the graph. If not, add one or both if needed.
            if !self.token_id_to_node.contains_key(&pool.token0.id) {
                self.add_token(pool.token0.clone());
            }
            if !self.token_id_to_node.contains_key(&pool.token1.id) {
                self.add_token(pool.token1.clone());
            }
            let node0 = self.token_id_to_node[&pool.token0.id];
            let node1 = self.token_id_to_node[&pool.token1.id];
            // if the pool id is in the edge, skip
            if self.graph.contains_edge(node0, node1) {
                continue;
            }
            else {
                self.add_edge(node0, node1, vec![pool.clone()]);
            }
        }
        Ok(())
    }

    // Returns ALL cycles of tokens using DFS
    // Cycles must be at least length 3 (contain 3 different nodes)
    pub fn find_token_cycles(
        &self,
        start_token_id: &str,
        max_cycle_length: Option<usize>,
    ) -> Vec<Vec<NodeIndex>> {
        // Find the starting node
        let start_node = match self.token_id_to_node.get(start_token_id) {
            Some(node_index) => *node_index,
            None => return Vec::new(),
        };

        let max_length = max_cycle_length.unwrap_or(usize::MAX);
        let mut cycles = Vec::new();
        let mut visited = HashSet::new();
        let mut path = Vec::new();
        let mut found_cycles = HashSet::new(); // Track unique cycles

        println!("Starting cycle search from token {} at node {:?} with max length {}", 
                 start_token_id, start_node, max_length);
        println!("Graph has {} nodes and {} edges", self.graph.node_count(), self.graph.edge_count());

        self.dfs_find_all_cycles(
            start_node,
            start_token_id,
            max_length,
            &mut visited,
            &mut path,
            &mut cycles,
            &mut found_cycles,
        );

        println!("Found {} cycles total", cycles.len());
        
        cycles
    }

    fn dfs_find_all_cycles(
        &self,
        current: NodeIndex,
        start_token_id: &str,
        max_cycle_length: usize,
        visited: &mut HashSet<NodeIndex>,
        path: &mut Vec<NodeIndex>,
        cycles: &mut Vec<Vec<NodeIndex>>,
        found_cycles: &mut HashSet<Vec<NodeIndex>>,
    ) {
        // Stop if we've exceeded the maximum cycle length
        if path.len() > max_cycle_length {
            return;
        }

        // Mark current node as visited and add to path
        visited.insert(current);
        path.push(current);

        // Check all neighbors of the current node
        for edge in self.graph.edges(current) {
            let neighbor = edge.target();
            
            // Check if this neighbor is the starting token and path length >= 2
            // This ensures cycles are at least length 3 (path has 2 nodes + start = 3 total)
            if self.node_contains_token(neighbor, start_token_id) && path.len() >= 2 {
                // Found a valid cycle back to the starting token
                let mut cycle = path.clone();
                cycle.push(neighbor); // Complete the cycle by adding the start node
                let cycle_len = cycle.len();
                
                // Only add cycles that are actually different tokens (no self-loops)
                // For a valid cycle, we should have cycle_len - 1 unique tokens (excluding the repeated start token)
                // AND at least 3 unique tokens total (for a meaningful arbitrage cycle)
                let unique_tokens = cycle.iter().collect::<std::collections::HashSet<_>>().len();
                
                if cycle_len >= 3 && unique_tokens == cycle_len - 1 && unique_tokens >= 3 {
                    // Create a normalized version of the cycle for duplicate checking
                    // Normalize by rotating to start with the smallest node index
                    let normalized_cycle = self.normalize_cycle(&cycle);
                    
                    // Check if we've already found this cycle
                    if !found_cycles.contains(&normalized_cycle) {
                        found_cycles.insert(normalized_cycle.clone());
                        cycles.push(cycle);
                        let cycle_str = self.format_cycle_with_tokens(&cycles.last().unwrap());
                        println!("Found cycle #{}: {} (length: {})", cycles.len(), cycle_str, cycle_len);
                    }
                }
                // Continue searching for other cycles
            } else if !visited.contains(&neighbor) {
                // Recursively explore unvisited neighbors
                self.dfs_find_all_cycles(
                    neighbor,
                    start_token_id,
                    max_cycle_length,
                    visited,
                    path,
                    cycles,
                    found_cycles,
                );
            }
        }

        // Backtrack: remove current node from visited and path
        visited.remove(&current);
        path.pop();
    }

    // Normalize a cycle by rotating it to start with the smallest node index
    fn normalize_cycle(&self, cycle: &[NodeIndex]) -> Vec<NodeIndex> {
        if cycle.is_empty() {
            return Vec::new();
        }
        
        // Find the index of the smallest node (excluding the last duplicate)
        let mut min_index = 0;
        let mut min_node = cycle[0];
        
        for (i, &node) in cycle.iter().enumerate() {
            if i == cycle.len() - 1 {
                break; // Skip the last duplicate node
            }
            if node.index() < min_node.index() {
                min_index = i;
                min_node = node;
            }
        }
        
        // Rotate the cycle to start with the smallest node
        let mut normalized = Vec::new();
        for i in 0..cycle.len() - 1 { // Exclude the last duplicate
            let index = (min_index + i) % (cycle.len() - 1);
            normalized.push(cycle[index]);
        }
        normalized.push(normalized[0]); // Add the duplicate start node
        
        normalized
    }

    fn node_contains_token(&self, node_index: NodeIndex, token_id: &str) -> bool {
        if let Some(node) = self.graph.node_weight(node_index) {
            node.token.id == token_id
        } else {
            false
        }
    }

    fn format_cycle_with_tokens(&self, cycle: &[NodeIndex]) -> String {
        let mut formatted = String::new();
        
        for (i, &node_index) in cycle.iter().enumerate() {
            if let Some(node) = self.graph.node_weight(node_index) {
                if i > 0 {
                    formatted.push_str(" -> ");
                }
                formatted.push_str(&node.token.symbol);
            }
        }
        
        formatted
    }

    // Get all pools involved in a cycle
    pub fn get_cycle_pools(&self, cycle: &[NodeIndex]) -> Vec<Pool> {
        let mut pools = Vec::new();
        
        for i in 0..cycle.len() {
            let current = cycle[i];
            let next = cycle[(i + 1) % cycle.len()];
            
            if let Some(edge_index) = self.graph.find_edge(current, next) {
                if let Some(edge) = self.graph.edge_weight(edge_index) {
                    pools.extend(edge.pools.clone());
                }
            }
        }
        
        pools
    }
}   