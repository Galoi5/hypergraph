pub const UNISWAP_V3_POPULATE_QUERY: &str = r#"
{
  pools(first: 100, orderBy: totalValueLockedUSD, orderDirection: desc) {
    id
    feeTier
    token0 {
      id
      symbol
      name
      decimals
    }
    token1 {
      id
      symbol
      name
      decimals
    }
  }
}
"#;

pub const UNISWAP_V4_POPULATE_QUERY: &str = r#"
{
  pools(first: 100, orderBy: totalValueLockedETH, orderDirection: desc) {
    id
    feeTier
    token0 {
      id
      symbol
      name
      decimals
    }
    token1 {
      id
      symbol
      name
      decimals
    }
  }
}
"#;

pub const AERODROME_POPULATE_QUERY: &str = r#"
{
  pools(first: 100, orderBy: totalValueLockedETH, orderDirection: desc) {
    id
    feeTier
    token0 {
      id
      symbol
      name
      decimals
    }
    token1 {
      id
      symbol
      name
      decimals
    }
  }
}
"#;