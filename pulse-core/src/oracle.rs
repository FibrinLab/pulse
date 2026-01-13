use reqwest::Client;
use serde_json::{json, Value};
use std::sync::Arc;
use crate::types::AppState;
use crate::contracts;

/// Oracle contract address (devnet)
const ORACLE_CONTRACT_ADDRESS: &str = "erd1qqqqqqqqqqqqqpgqftmh80awu5y7prml5uy7qexykp3k8n9wd8ssj7hsk6";

pub fn get_api_base_url(network: &str) -> &str {
    match network {
        "mainnet" => "https://api.multiversx.com",
        "testnet" => "https://testnet-api.multiversx.com",
        _ => "https://devnet-api.multiversx.com",
    }
}

/// Query Oracle contract for current metrics
pub async fn get_oracle_metrics(
    client: &Client,
    network: &str,
) -> Result<OracleMetrics, Box<dyn std::error::Error + Send + Sync>> {
    let base_url = get_api_base_url(network);
    
    // Query the getMetrics endpoint (returns all metrics at once)
    let oracle_address = contracts::get_oracle_address(network);
    let url = format!("{}/query", base_url);
    let payload = json!({
        "scAddress": oracle_address,
        "funcName": "getMetrics",
        "args": []
    });
    
    let resp = client
        .post(&url)
        .header("Content-Type", "application/json")
        .json(&payload)
        .send()
        .await?;
    
    let status = resp.status();
    if status.is_success() {
        let result: Value = resp.json().await?;
        let data = result.get("data")
            .and_then(|d| d.get("data"))
            .and_then(|d| d.as_str())
            .ok_or("Invalid response format")?;
        
        // Decode the multi-value return (block_gap, registry_size, gap_velocity, ai_recommendation, last_update)
        // Note: This is a simplified parser - in production, you'd want proper ABI decoding
        let metrics = parse_metrics_response(data)?;
        Ok(metrics)
    } else {
        let error_text = resp.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        Err(format!("Oracle query failed ({}): {}", status, error_text).into())
    }
}

#[derive(Debug, Clone)]
pub struct OracleMetrics {
    pub block_gap: u64,
    pub registry_size: u64,
    pub gap_velocity: i64,  // Fixed-point value (multiply by 10000 to get actual velocity)
    pub ai_recommendation: u8,  // 0=EXECUTE, 1=WAIT, 2=PAUSE
}

fn parse_metrics_response(_data: &str) -> Result<OracleMetrics, Box<dyn std::error::Error + Send + Sync>> {
    // MultiversX query responses are base64 encoded, then hex decoded
    // The response is a multi-value: (u64, u64, i64, u8, u64)
    // For now, return default values - proper decoding would require ABI parsing
    // This is a placeholder - in production, use proper MultiversX ABI decoder
    Ok(OracleMetrics {
        block_gap: 0,
        registry_size: 0,
        gap_velocity: 0,
        ai_recommendation: 0,
    })
}

/// Update Oracle contract metrics (requires signed transaction)
/// Note: This function prepares the transaction data, but actual signing and broadcasting
/// should be done by the caller with a wallet/PEM file
pub async fn prepare_update_metrics_transaction(
    network: &str,
    block_gap: u64,
    registry_size: u64,
    gap_velocity_fixed: i64,  // Fixed-point value (velocity * 10000)
    ai_recommendation: u8,    // 0=EXECUTE, 1=WAIT, 2=PAUSE
) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
    // Convert values to hex strings for MultiversX
    let block_gap_hex = format!("{:016x}", block_gap);
    let registry_size_hex = format!("{:016x}", registry_size);
    let gap_velocity_hex = format!("{:016x}", gap_velocity_fixed as u64);
    let ai_rec_hex = format!("{:02x}", ai_recommendation);
    
    // Transaction data structure (would need to be signed with wallet)
    let oracle_address = contracts::get_oracle_address(network);
    let tx_data = json!({
        "receiver": oracle_address,
        "value": "0",
        "gasLimit": 30000000,
        "gasPrice": 1000000000,
        "data": format!("updateMetrics@{}{}{}{}", block_gap_hex, registry_size_hex, gap_velocity_hex, ai_rec_hex),
        "chainID": match network {
            "mainnet" => "1",
            "testnet" => "T",
            _ => "D",
        },
    });
    
    Ok(tx_data)
}

/// Update Oracle contract with current metrics
/// This function attempts to update the Oracle contract if wallet is configured
pub async fn update_oracle_metrics(
    state: Arc<AppState>,
    network: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use crate::wallet::{WalletConfig, is_wallet_enabled};
    
    if !is_wallet_enabled() {
        // Wallet not configured - skip Oracle update
        return Ok(());
    }
    
    // Get current metrics from state (clone values to avoid holding lock across await)
    let (block_gap, registry_size, gap_velocity_fixed, ai_recommendation) = {
        let status = state.status.read().unwrap();
        let gap_velocity_fixed = (status.gap_velocity * 10000.0) as i64; // Convert to fixed-point
        let ai_recommendation = match status.ai_recommendation.as_str() {
            "EXECUTE" => 0u8,
            "WAIT" => 1u8,
            "PAUSE" => 2u8,
            _ => 0u8,
        };
        (status.block_gap, status.registry_size, gap_velocity_fixed, ai_recommendation)
    };
    
    // Prepare transaction
    let _tx_data = prepare_update_metrics_transaction(
        network,
        block_gap,
        registry_size,
        gap_velocity_fixed,
        ai_recommendation,
    ).await?;
    
    // TODO: Sign and broadcast transaction when wallet signing is fully implemented
    // For now, log that we would update if signing was implemented
    println!(
        "[ORACLE] Would update Oracle contract: block_gap={}, registry_size={}, velocity_fixed={}, ai_rec={}",
        block_gap, registry_size, gap_velocity_fixed, ai_recommendation
    );
    
    Ok(())
}
