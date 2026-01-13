use reqwest::Client;
use serde_json::Value;
use crate::types::{BlockSummary, MetachainBlockDetails};

pub fn get_api_base_url(network: &str) -> &str {
    match network {
        "mainnet" => "https://api.multiversx.com",
        "testnet" => "https://testnet-api.multiversx.com",
        _ => "https://devnet-api.multiversx.com",
    }
}

pub async fn fetch_latest_blocks(
    client: &Client,
    network: &str,
) -> Result<Vec<BlockSummary>, Box<dyn std::error::Error + Send + Sync>> {
    let base_url = get_api_base_url(network);
    let url = format!("{}/blocks?size=10", base_url);
    let resp = client.get(&url).send().await?;
    let blocks: Vec<BlockSummary> = resp.json().await?;
    Ok(blocks)
}

pub async fn fetch_metachain_details(
    client: &Client,
    hash: &str,
    network: &str,
) -> Result<MetachainBlockDetails, Box<dyn std::error::Error + Send + Sync>> {
    let base_url = get_api_base_url(network);
    let url = format!("{}/blocks/{}", base_url, hash);
    let resp = client.get(&url).send().await?;
    let details: MetachainBlockDetails = resp.json().await?;
    Ok(details)
}

pub async fn broadcast_transaction(
    client: &Client,
    signed_tx_hex: &str,
    network: &str,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let base_url = get_api_base_url(network);
    let url = format!("{}/transactions", base_url);
    
    // MultiversX API expects transaction in hex format
    let payload = serde_json::json!({
        "tx": signed_tx_hex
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
        // Extract transaction hash from response
        let tx_hash = result.get("txHash")
            .or_else(|| result.get("hash"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        Ok(tx_hash)
    } else {
        let error_text = resp.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        Err(format!("Transaction broadcast failed ({}): {}", status, error_text).into())
    }
}
