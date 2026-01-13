use chrono::Utc;
use reqwest::Client;
use std::{
    collections::BinaryHeap,
    sync::Arc,
    time::Duration,
};
use tokio::time;
use crate::types::{AppState, TransactionStatus};
use crate::api::broadcast_transaction;
use crate::reputation::calculate_reputation;
use crate::webhooks::send_webhook_notification;

const RESOURCE_LOCK_TIMEOUT_MS: u64 = 60000; // 60 seconds timeout for resource locks
const DEFAULT_MAX_RETRIES: u32 = 3;

pub async fn run_execution_processor(state: Arc<AppState>) {
    let mut interval = time::interval(Duration::from_millis(500)); // Check every 500ms
    println!("[EXECUTOR] Started AI-controlled execution processor (500ms interval)");
    println!("[EXECUTOR] Features: Priority queue, expiration, retry logic, resource lock timeouts, webhooks");
    
    loop {
        interval.tick().await;
        
        // Cleanup expired resource locks
        cleanup_expired_locks(&state);
        
        // Cleanup expired transactions from queue
        cleanup_expired_transactions(&state);
        
        // Get current AI recommendation
        let should_execute = {
            let status = state.status.read().unwrap();
            status.ai_recommendation == "EXECUTE" && status.status != "STOP"
        };
        
        if !should_execute {
            // AI says pause/wait - skip execution this cycle
            continue;
        }
        
        // Process queue (execute up to 5 transactions per cycle)
        let mut executed_count = 0;
        let max_per_cycle = 5;
        
        while executed_count < max_per_cycle {
            // Pop next transaction from priority queue (highest priority first)
            let next_transaction = {
                let mut queue = state.execution_queue.write().unwrap();
                queue.pop()
            };
            
            if let Some(mut tx) = next_transaction {
                // Check if transaction has expired
                let now = Utc::now().timestamp_millis() as u64;
                if let Some(expires_at) = tx.expires_at {
                    if now > expires_at {
                        // Transaction expired
                        tx.status = TransactionStatus::Expired;
                        update_transaction_status(&state, &tx);
                        send_webhook_notification_async(&state, &tx, "expired", None, Some("Transaction expired"));
                        continue;
                    }
                }
                
                // Check resource conflicts
                let has_conflicts = {
                    let locks = state.resource_locks.read().unwrap();
                    tx.resources.iter().any(|r| {
                        if let Some((locked_by, _)) = locks.get(r) {
                            locked_by != &tx.agent_id
                        } else {
                            false
                        }
                    })
                };
                
                if has_conflicts {
                    // Transaction has conflicts, put it back in queue
                    let mut queue = state.execution_queue.write().unwrap();
                    queue.push(tx);
                    break; // No more transactions can execute (all have conflicts)
                }
                
                // Lock resources with timestamp
                {
                    let mut locks = state.resource_locks.write().unwrap();
                    for resource in &tx.resources {
                        locks.insert(resource.clone(), (tx.agent_id.clone(), now));
                    }
                }
                
                // Update status to executing
                tx.status = TransactionStatus::Executing;
                update_transaction_status(&state, &tx);
                
                // Mark as executing
                {
                    let mut executing = state.executing_transactions.write().unwrap();
                    executing.insert(tx.transaction_id.clone(), tx.clone());
                }
                
                println!("[EXECUTOR] Executing transaction {} from agent '{}' (priority: {}, retry: {}/{}, resources: {:?})", 
                    tx.transaction_id, tx.agent_id, tx.priority, tx.retry_count, tx.max_retries, tx.resources);
                
                // Actually execute the transaction if signed_transaction is provided
                let (execution_success, tx_hash, error_msg) = if let Some(signed_tx) = &tx.signed_transaction {
                    let network = state.network.read().unwrap().clone();
                    let client = Client::new();
                    match broadcast_transaction(&client, signed_tx, &network).await {
                        Ok(hash) => {
                            println!("[EXECUTOR] Transaction {} broadcast successfully! Hash: {}", tx.transaction_id, hash);
                            (true, Some(hash), None)
                        }
                        Err(e) => {
                            let err_msg = e.to_string();
                            eprintln!("[EXECUTOR] Failed to broadcast transaction {}: {}", tx.transaction_id, err_msg);
                            (false, None, Some(err_msg))
                        }
                    }
                } else {
                    // No signed transaction provided - simulate execution (for demo/development)
                    println!("[EXECUTOR] No signed transaction provided for {}, simulating execution", tx.transaction_id);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    (true, None, None) // Simulated success
                };
                
                // Handle execution result
                if execution_success {
                    // Success - update status and metrics
                    tx.status = TransactionStatus::Completed { 
                        tx_hash: tx_hash.clone().unwrap_or_else(|| "simulated".to_string()) 
                    };
                    update_transaction_status(&state, &tx);
                    
                    // Update agent health metrics and reputation
                    {
                        let mut agents = state.agents.write().unwrap();
                        if let Some(agent) = agents.get_mut(&tx.agent_id) {
                            agent.total_executions += 1;
                            agent.successful_executions += 1;
                            agent.last_execution_time = Some(Utc::now().timestamp() as u64);
                            agent.reputation_score = calculate_reputation(
                                agent.total_executions,
                                agent.successful_executions,
                                agent.registered_at,
                            );
                        }
                    }
                    
                    // Send webhook notification
                    send_webhook_notification_async(&state, &tx, "completed", tx_hash.as_deref(), None);
                } else {
                    // Failure - check if we should retry
                    let should_retry = tx.retry_count < tx.max_retries;
                    
                    if should_retry {
                        // Retry - put back in queue with exponential backoff
                        tx.retry_count += 1;
                        tx.last_retry_at = Some(now);
                        tx.status = TransactionStatus::Queued;
                        
                        // Calculate backoff delay: 2^retry_count seconds (min 1s, max 60s)
                        let backoff_secs = (2_u64.pow(tx.retry_count - 1)).min(60);
                        tx.expires_at = Some(now + (backoff_secs * 1000));
                        
                        // Put back in queue
                        let mut queue = state.execution_queue.write().unwrap();
                        queue.push(tx.clone());
                        
                        println!("[EXECUTOR] Transaction {} failed, retrying ({}/{}) after {}s backoff", 
                            tx.transaction_id, tx.retry_count, tx.max_retries, backoff_secs);
                    } else {
                        // Max retries exceeded - mark as failed
                        let error_message = error_msg.clone().unwrap_or_else(|| "Max retries exceeded".to_string());
                        tx.status = TransactionStatus::Failed { 
                            error: error_message.clone()
                        };
                        update_transaction_status(&state, &tx);
                        
                        // Update agent metrics
                        {
                            let mut agents = state.agents.write().unwrap();
                            if let Some(agent) = agents.get_mut(&tx.agent_id) {
                                agent.total_executions += 1;
                                agent.failed_executions += 1;
                                agent.last_execution_time = Some(Utc::now().timestamp() as u64);
                                agent.reputation_score = calculate_reputation(
                                    agent.total_executions,
                                    agent.successful_executions,
                                    agent.registered_at,
                                );
                            }
                        }
                        
                        // Send webhook notification
                        send_webhook_notification_async(&state, &tx, "failed", None, Some(&error_message));
                    }
                }
                
                // Unlock resources
                {
                    let mut locks = state.resource_locks.write().unwrap();
                    for resource in &tx.resources {
                        locks.remove(resource);
                    }
                }
                
                // Remove from executing
                {
                    let mut executing = state.executing_transactions.write().unwrap();
                    executing.remove(&tx.transaction_id);
                }
                
                executed_count += 1;
            } else {
                // Queue is empty
                break;
            }
        }
        
        if executed_count > 0 {
            println!("[EXECUTOR] Executed {} transactions this cycle", executed_count);
        }
    }
}

fn cleanup_expired_locks(state: &Arc<AppState>) {
    let now = Utc::now().timestamp_millis() as u64;
    let mut locks = state.resource_locks.write().unwrap();
    let expired_resources: Vec<String> = locks.iter()
        .filter(|(_, (_, locked_at))| now - locked_at > RESOURCE_LOCK_TIMEOUT_MS)
        .map(|(resource, _)| resource.clone())
        .collect();
    
    for resource in expired_resources {
        locks.remove(&resource);
        println!("[EXECUTOR] Released expired resource lock: {}", resource);
    }
}

fn cleanup_expired_transactions(state: &Arc<AppState>) {
    let now = Utc::now().timestamp_millis() as u64;
    let mut queue = state.execution_queue.write().unwrap();
    let mut expired_txs = Vec::new();
    let mut valid_txs = BinaryHeap::new();
    
    // Separate expired and valid transactions
    while let Some(tx) = queue.pop() {
        if let Some(expires_at) = tx.expires_at {
            if now > expires_at {
                expired_txs.push(tx);
            } else {
                valid_txs.push(tx);
            }
        } else {
            valid_txs.push(tx);
        }
    }
    
    // Update status for expired transactions
    for mut tx in expired_txs {
        tx.status = TransactionStatus::Expired;
        update_transaction_status(state, &tx);
        send_webhook_notification_async(state, &tx, "expired", None, Some("Transaction expired"));
    }
    
    // Restore valid transactions
    *queue = valid_txs;
}

fn update_transaction_status(state: &Arc<AppState>, tx: &crate::types::QueuedTransaction) {
    let mut statuses = state.transaction_statuses.write().unwrap();
    statuses.insert(tx.transaction_id.clone(), tx.clone());
}

fn send_webhook_notification_async(state: &Arc<AppState>, tx: &crate::types::QueuedTransaction, status: &str, tx_hash: Option<&str>, error: Option<&str>) {
    // Get agent's webhook URL
    let webhook_url = {
        let agents = state.agents.read().unwrap();
        agents.get(&tx.agent_id)
            .and_then(|a| a.webhook_url.as_ref())
            .map(|url| url.clone())
    };
    
    if let Some(url) = webhook_url {
        let tx_id = tx.transaction_id.clone();
        let agent_id = tx.agent_id.clone();
        let status_str = status.to_string();
        let tx_hash_str = tx_hash.map(|s| s.to_string());
        let error_str = error.map(|s| s.to_string());
        tokio::spawn(async move {
            send_webhook_notification(&url, &tx_id, &agent_id, &status_str, tx_hash_str.as_deref(), error_str.as_deref()).await;
        });
    }
}
