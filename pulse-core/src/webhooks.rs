use reqwest::Client;
use serde_json::json;

/// Send webhook notification for transaction status
pub async fn send_webhook_notification(
    webhook_url: &str,
    transaction_id: &str,
    agent_id: &str,
    status: &str,
    tx_hash: Option<&str>,
    error: Option<&str>,
) {
    let client = Client::new();
    let payload = json!({
        "transaction_id": transaction_id,
        "agent_id": agent_id,
        "status": status,
        "tx_hash": tx_hash,
        "error": error,
        "timestamp": chrono::Utc::now().timestamp_millis(),
    });

    match client
        .post(webhook_url)
        .json(&payload)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
    {
        Ok(resp) => {
            if resp.status().is_success() {
                println!("[WEBHOOK] Notification sent for transaction {}: {}", transaction_id, status);
            } else {
                eprintln!("[WEBHOOK] Failed to send notification for transaction {}: HTTP {}", transaction_id, resp.status());
            }
        }
        Err(e) => {
            eprintln!("[WEBHOOK] Error sending notification for transaction {}: {}", transaction_id, e);
        }
    }
}
