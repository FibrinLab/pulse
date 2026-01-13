//! Smart Contract Integration Module
//!
//! This module provides integration with the deployed PULSE smart contracts:
//! - Oracle Contract: Stores network metrics onchain
//! - Conditional Execution Contract: Enables conditional transaction execution
//!
//! **Note:** Writing to contracts (e.g., updating Oracle metrics) requires signed transactions.
//! For production use, you'll need to integrate wallet/PEM file signing.
//!
//! Contract Addresses (Devnet):
//! - Oracle: erd1qqqqqqqqqqqqqpgqftmh80awu5y7prml5uy7qexykp3k8n9wd8ssj7hsk6
//! - Conditional Execution: erd1qqqqqqqqqqqqqpgq6p9drr32enejy9s4hqxdxqt3quafxcaxd8ssrhpnnl

/// Oracle contract address (devnet)
pub const ORACLE_CONTRACT_ADDRESS: &str = "erd1qqqqqqqqqqqqqpgqftmh80awu5y7prml5uy7qexykp3k8n9wd8ssj7hsk6";

/// Conditional Execution contract address (devnet)
pub const CONDITIONAL_EXECUTION_CONTRACT_ADDRESS: &str = "erd1qqqqqqqqqqqqqpgq6p9drr32enejy9s4hqxdxqt3quafxcaxd8ssrhpnnl";

/// Get contract address based on network
pub fn get_oracle_address(network: &str) -> &str {
    // For now, only devnet is deployed
    // TODO: Add testnet/mainnet addresses when deployed
    match network {
        "devnet" => ORACLE_CONTRACT_ADDRESS,
        _ => ORACLE_CONTRACT_ADDRESS, // Default to devnet
    }
}

pub fn get_conditional_execution_address(network: &str) -> &str {
    // For now, only devnet is deployed
    // TODO: Add testnet/mainnet addresses when deployed
    match network {
        "devnet" => CONDITIONAL_EXECUTION_CONTRACT_ADDRESS,
        _ => CONDITIONAL_EXECUTION_CONTRACT_ADDRESS, // Default to devnet
    }
}
