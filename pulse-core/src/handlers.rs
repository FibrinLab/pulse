use axum::{
    extract::{Path, State},
    Json,
};

const DEFAULT_MAX_RETRIES: u32 = 3;
use chrono::Utc;
use serde_json::Value;
use std::{
    collections::hash_map::DefaultHasher,
    sync::Arc,
    hash::{Hash, Hasher},
};
use crate::types::{
    AppState, PulseStatus, AgentRegistrationRequest, AgentRegistrationResponse,
    TransactionRequest, TransactionResponse, QueueStatusResponse, AgentHealthResponse,
    ConflictInfo, CancelTransactionRequest, CancelTransactionResponse,
    NetworkRequest, Agent, QueuedTransaction,
};
use crate::reputation::calculate_reputation;

// --- Core API Handlers ---

pub async fn get_status(State(state): State<Arc<AppState>>) -> Json<PulseStatus> {
    let mut status = state.status.read().unwrap().clone();
    // Ensure network is always up to date
    status.network = state.network.read().unwrap().clone();
    Json(status)
}

pub async fn get_ai_decisions(State(state): State<Arc<AppState>>) -> Json<Value> {
    let log = state.ai_decision_log.read().unwrap();
    let decisions: Vec<Value> = log.iter().map(|entry| {
        serde_json::json!({
            "timestamp": entry.timestamp,
            "recommendation": entry.recommendation,
            "predicted_block_gap": entry.predicted_block_gap,
            "congestion_probability": entry.congestion_probability,
            "block_gap": entry.block_gap,
            "gap_velocity": entry.gap_velocity,
        })
    }).collect();
    Json(serde_json::json!({
        "decisions": decisions,
        "count": decisions.len(),
    }))
}

pub async fn toggle_chaos(State(state): State<Arc<AppState>>) -> Json<Value> {
    let mut chaos = state.chaos_mode.write().unwrap();
    let was_enabled = *chaos;
    *chaos = !*chaos;
    
    // When disabling chaos mode, clear the history to remove artificially inflated values
    // This allows metrics to return to normal immediately
    if was_enabled && !*chaos {
        let mut history = state.block_gap_history.write().unwrap();
        history.clear();
        drop(history);
        println!("[CHAOS] Mode DISABLED - Cleared block gap history to return to normal metrics");
    } else {
        println!("[CHAOS] Mode {} - Artificial block gap injection {}", 
            if *chaos { "ENABLED" } else { "DISABLED" },
            if *chaos { "ACTIVE" } else { "INACTIVE" }
        );
    }
    
    Json(serde_json::json!({ "chaos_mode": *chaos }))
}

pub async fn set_network(State(state): State<Arc<AppState>>, Json(req): Json<NetworkRequest>) -> Json<Value> {
    let network = req.network.to_lowercase();
    if network == "devnet" || network == "testnet" || network == "mainnet" {
        let old_network = state.network.read().unwrap().clone();
        let mut current_network = state.network.write().unwrap();
        *current_network = network.clone();
        
        println!("[NETWORK] Switching from {} to {}", old_network.to_uppercase(), network.to_uppercase());
        
        // Reset state when switching networks
        let mut registry = state.proposal_registry.write().unwrap();
        let registry_size = registry.len();
        registry.clear();
        drop(registry);
        let mut gap_history = state.block_gap_history.write().unwrap();
        gap_history.clear();
        drop(gap_history);
        let mut processed = state.processed_metachain_blocks.write().unwrap();
        processed.clear();
        drop(processed);
        let mut status = state.status.write().unwrap();
        status.last_proposed_block = 0;
        status.last_executed_block = 0;
        status.network = network.clone();
        status.block_gap = 0;
        status.registry_size = 0;
        status.gap_velocity = 0.0;
        status.predicted_block_gap = 0;
        status.congestion_probability = 0.0;
        status.ai_recommendation = "EXECUTE".to_string();
        status.lag_ms = 0;
        
        println!("[NETWORK] State reset: cleared {} registry entries, block gap history, and processed blocks", registry_size);
        println!("[NETWORK] Now monitoring: {}", network.to_uppercase());
        
        Json(serde_json::json!({ "network": network, "status": "switched" }))
    } else {
        eprintln!("[ERROR] Invalid network requested: {} (must be 'devnet', 'testnet', or 'mainnet')", network);
        Json(serde_json::json!({ "error": "Invalid network. Use 'devnet', 'testnet', or 'mainnet'" }))
    }
}

// --- Agent Execution Gateway Handlers ---

pub async fn register_agent(State(state): State<Arc<AppState>>, Json(req): Json<AgentRegistrationRequest>) -> Json<AgentRegistrationResponse> {
    let priority = req.priority.unwrap_or(5).min(10).max(1);
    let now = Utc::now().timestamp() as u64;
    
    let initial_reputation = calculate_reputation(0, 0, now);
    let agent = Agent {
        id: req.id.clone(),
        name: req.name.clone(),
        registered_at: now,
        priority,
        total_executions: 0,
        successful_executions: 0,
        failed_executions: 0,
        last_execution_time: None,
        reputation_score: initial_reputation,
        webhook_url: req.webhook_url.clone(),
    };
    
    let mut agents = state.agents.write().unwrap();
    let already_exists = agents.contains_key(&req.id);
    
    if already_exists {
        Json(AgentRegistrationResponse {
            agent_id: req.id.clone(),
            status: "error".to_string(),
            message: format!("Agent '{}' is already registered", req.id),
        })
    } else {
        agents.insert(req.id.clone(), agent);
        println!("[AGENT] Registered agent: {} (priority: {})", req.id, priority);
        Json(AgentRegistrationResponse {
            agent_id: req.id.clone(),
            status: "registered".to_string(),
            message: format!("Agent '{}' registered successfully", req.id),
        })
    }
}

pub async fn delete_agent(
    Path(agent_id): Path<String>,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Value>, Json<Value>> {
    // Check if agent exists
    let exists = {
        let agents = state.agents.read().unwrap();
        agents.contains_key(&agent_id)
    };
    
    if !exists {
        return Err(Json(serde_json::json!({ 
            "error": format!("Agent '{}' not found", agent_id) 
        })));
    }
    
    // Remove agent
    {
        let mut agents = state.agents.write().unwrap();
        agents.remove(&agent_id);
        println!("[AGENT] Agent '{}' deleted", agent_id);
    }
    
    // Clean up queued transactions for this agent
    {
        let mut queue = state.execution_queue.write().unwrap();
        let mut new_queue = std::collections::BinaryHeap::new();
        let mut removed_count = 0;
        while let Some(tx) = queue.pop() {
            if tx.agent_id != agent_id {
                new_queue.push(tx);
            } else {
                removed_count += 1;
            }
        }
        *queue = new_queue;
        if removed_count > 0 {
            println!("[AGENT] Removed {} queued transactions for agent '{}'", removed_count, agent_id);
        }
    }
    
    // Clean up resource locks held by this agent
    {
        let mut locks = state.resource_locks.write().unwrap();
        let resources_to_remove: Vec<String> = locks.iter()
            .filter(|(_, (locked_by, _))| locked_by == &agent_id)
            .map(|(resource, _)| resource.clone())
            .collect();
        let lock_count = resources_to_remove.len();
        for resource in resources_to_remove {
            locks.remove(&resource);
        }
        if lock_count > 0 {
            println!("[AGENT] Released {} resource locks for agent '{}'", lock_count, agent_id);
        }
    }
    
    // Clean up executing transactions for this agent
    {
        let mut executing = state.executing_transactions.write().unwrap();
        let tx_to_remove: Vec<String> = executing.iter()
            .filter(|(_, tx)| tx.agent_id == agent_id)
            .map(|(tx_id, _)| tx_id.clone())
            .collect();
        for tx_id in tx_to_remove {
            executing.remove(&tx_id);
        }
    }
    
    Ok(Json(serde_json::json!({
        "agent_id": agent_id,
        "status": "deleted",
        "message": format!("Agent '{}' and all associated resources deleted successfully", agent_id),
    })))
}

pub async fn submit_transaction(
    Path(agent_id): Path<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<TransactionRequest>,
) -> Result<Json<TransactionResponse>, Json<Value>> {
    // Check if agent exists and get priority
    let agent_priority = {
        let agents = state.agents.read().unwrap();
        let agent = agents.get(&agent_id).ok_or_else(|| {
            Json(serde_json::json!({ "error": format!("Agent '{}' not found. Register first.", agent_id) }))
        })?;
        agent.priority
    };
    
    // Determine priority (use request priority or agent's default)
    let priority = req.priority.unwrap_or(agent_priority).min(10).max(1);
    
    // Generate transaction ID
    let mut hasher = DefaultHasher::new();
    Utc::now().timestamp_millis().hash(&mut hasher);
    agent_id.hash(&mut hasher);
    req.transaction_data.hash(&mut hasher);
    let transaction_id = format!("tx_{:x}", hasher.finish());
    
    // Check for resource conflicts
    let resources = req.resources.unwrap_or_default();
    let conflicting_resources: Vec<String> = {
        let locks = state.resource_locks.read().unwrap();
        resources.iter()
            .filter(|r| {
                if let Some((locked_by, _)) = locks.get(*r) {
                    locked_by != &agent_id
                } else {
                    false
                }
            })
            .cloned()
            .collect()
    };
    
    // Add to queue
    let now = Utc::now().timestamp_millis() as u64;
    let max_wait_ms = req.max_wait_ms;
    let expires_at = max_wait_ms.map(|wait_ms| now + wait_ms);
    let transaction = QueuedTransaction {
        transaction_id: transaction_id.clone(),
        agent_id: agent_id.clone(),
        transaction_data: req.transaction_data.clone(), // Keep for backward compatibility
        signed_transaction: req.signed_transaction.clone(),
        queued_at: now,
        priority,
        resources: resources.clone(),
        status: crate::types::TransactionStatus::Queued,
        expires_at,
        max_wait_ms,
        retry_count: 0,
        max_retries: req.max_retries.unwrap_or(DEFAULT_MAX_RETRIES),
        last_retry_at: None,
    };
    
    // Update transaction status
    {
        let mut statuses = state.transaction_statuses.write().unwrap();
        statuses.insert(transaction_id.clone(), transaction.clone());
    }
    
    let mut queue = state.execution_queue.write().unwrap();
    queue.push(transaction);
    let queue_size = queue.len();
    drop(queue);
    
    // Log conflicts if any
    if !conflicting_resources.is_empty() {
        println!("[CONFLICT] Agent '{}' transaction {} has conflicts on resources: {:?}", 
            agent_id, transaction_id, conflicting_resources);
    }
    
    println!("[AGENT] Agent '{}' submitted transaction {} (priority: {}, queue size: {}, resources: {:?})", 
        agent_id, transaction_id, priority, queue_size, resources);
    
    Ok(Json(TransactionResponse {
        transaction_id,
        status: if conflicting_resources.is_empty() { "queued".to_string() } else { "queued_with_conflicts".to_string() },
        queue_position: queue_size,
        estimated_wait_ms: (queue_size as u64) * 100, // Rough estimate: 100ms per transaction
    }))
}

pub async fn get_queue_status(Path(agent_id): Path<String>, State(state): State<Arc<AppState>>) -> Result<Json<QueueStatusResponse>, Json<Value>> {
    // Check if agent exists
    let agents = state.agents.read().unwrap();
    agents.get(&agent_id).ok_or_else(|| {
        Json(serde_json::json!({ "error": format!("Agent '{}' not found", agent_id) }))
    })?;
    drop(agents);
    
    let queue = state.execution_queue.read().unwrap();
    let status = state.status.read().unwrap();
    
    // Count transactions for this agent
    // Note: BinaryHeap doesn't support iteration, so we need to collect into Vec
    let agent_transactions: Vec<QueuedTransaction> = queue.iter()
        .filter(|tx| tx.agent_id == agent_id)
        .cloned()
        .collect();
    
    let queue_size = agent_transactions.len();
    let oldest_age = agent_transactions.iter()
        .map(|tx| Utc::now().timestamp_millis() as u64 - tx.queued_at)
        .min()
        .unwrap_or(0);
    
    // Find position in overall queue (considering priority)
    let mut position = 1;
    for tx in queue.iter() {
        if tx.agent_id == agent_id && tx.transaction_id == agent_transactions.first().map(|t| t.transaction_id.clone()).unwrap_or_default() {
            break;
        }
        if tx.priority > agent_transactions.first().map(|t| t.priority).unwrap_or(0) ||
           (tx.priority == agent_transactions.first().map(|t| t.priority).unwrap_or(0) && tx.queued_at < agent_transactions.first().map(|t| t.queued_at).unwrap_or(0)) {
            position += 1;
        }
    }
    
    let execution_paused = status.ai_recommendation == "PAUSE" || status.status == "STOP";
    
    Ok(Json(QueueStatusResponse {
        agent_id,
        queue_size,
        position,
        oldest_transaction_age_ms: oldest_age,
        ai_recommendation: status.ai_recommendation.clone(),
        execution_paused,
    }))
}

pub async fn get_agent_health(
    Path(agent_id): Path<String>,
    State(state): State<Arc<AppState>>,
) -> Result<Json<AgentHealthResponse>, Json<Value>> {
    let agents = state.agents.read().unwrap();
    let agent = agents.get(&agent_id).ok_or_else(|| {
        Json(serde_json::json!({ "error": format!("Agent '{}' not found", agent_id) }))
    })?;
    
    let success_rate = if agent.total_executions > 0 {
        agent.successful_executions as f64 / agent.total_executions as f64
    } else {
        0.0
    };
    
    Ok(Json(AgentHealthResponse {
        agent_id: agent.id.clone(),
        total_executions: agent.total_executions,
        successful_executions: agent.successful_executions,
        failed_executions: agent.failed_executions,
        success_rate,
        last_execution_time: agent.last_execution_time,
    }))
}

pub async fn check_conflicts(
    Path(agent_id): Path<String>,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Value>, Json<Value>> {
    let agents = state.agents.read().unwrap();
    agents.get(&agent_id).ok_or_else(|| {
        Json(serde_json::json!({ "error": format!("Agent '{}' not found", agent_id) }))
    })?;
    drop(agents);
    
    let queue = state.execution_queue.read().unwrap();
    let locks = state.resource_locks.read().unwrap();
    
    // Find all transactions for this agent and check conflicts
    // Note: BinaryHeap doesn't support iteration, so we need to collect into Vec
    let agent_transactions: Vec<QueuedTransaction> = queue.iter()
        .filter(|tx| tx.agent_id == agent_id)
        .cloned()
        .collect();
    
    let queue_count = agent_transactions.len();
    let mut all_conflicts: Vec<ConflictInfo> = Vec::new();
    for tx in &agent_transactions {
        for resource in &tx.resources {
            if let Some((locked_by, _)) = locks.get(resource) {
                if locked_by != &agent_id {
                    all_conflicts.push(ConflictInfo {
                        resource: resource.clone(),
                        locked_by_agent: locked_by.clone(),
                    });
                }
            }
        }
    }
    
    Ok(Json(serde_json::json!({
        "agent_id": agent_id,
        "has_conflicts": !all_conflicts.is_empty(),
        "conflicts": all_conflicts,
        "queued_transactions": queue_count,
    })))
}

pub async fn cancel_transaction(
    Path(agent_id): Path<String>,
    State(state): State<Arc<AppState>>,
    Json(req): Json<CancelTransactionRequest>,
) -> Result<Json<CancelTransactionResponse>, Json<Value>> {
    // Check if agent exists
    let agents = state.agents.read().unwrap();
    agents.get(&agent_id).ok_or_else(|| {
        Json(serde_json::json!({ "error": format!("Agent '{}' not found", agent_id) }))
    })?;
    drop(agents);
    
    let transaction_id = req.transaction_id.clone();
    let mut queue = state.execution_queue.write().unwrap();
    
    // Remove transaction from queue (rebuild BinaryHeap without the specified transaction)
    let mut new_queue = std::collections::BinaryHeap::new();
    let mut found = false;
    while let Some(tx) = queue.pop() {
        if tx.transaction_id == transaction_id && tx.agent_id == agent_id {
            found = true;
            // Skip this transaction (don't add to new_queue)
            // Update status
            let mut statuses = state.transaction_statuses.write().unwrap();
            let mut cancelled_tx = tx.clone();
            cancelled_tx.status = crate::types::TransactionStatus::Cancelled;
            statuses.insert(transaction_id.clone(), cancelled_tx);
        } else {
            new_queue.push(tx);
        }
    }
    
    *queue = new_queue;
    
    if found {
        println!("[AGENT] Agent '{}' cancelled transaction {}", agent_id, transaction_id);
        Ok(Json(CancelTransactionResponse {
            transaction_id: transaction_id.clone(),
            status: "cancelled".to_string(),
            message: format!("Transaction {} cancelled successfully", transaction_id),
        }))
    } else {
        Err(Json(serde_json::json!({ 
            "error": format!("Transaction '{}' not found in queue for agent '{}'", transaction_id, agent_id) 
        })))
    }
}

pub async fn list_agents(State(state): State<Arc<AppState>>) -> Json<Value> {
    let agents = state.agents.read().unwrap();
    let queue = state.execution_queue.read().unwrap();
    
    let agent_list: Vec<Value> = agents.iter().map(|(id, agent)| {
        let queue_count = queue.iter().filter(|tx| tx.agent_id == *id).count();
        let success_rate = if agent.total_executions > 0 {
            agent.successful_executions as f64 / agent.total_executions as f64
        } else {
            0.0
        };
        serde_json::json!({
            "id": agent.id,
            "name": agent.name,
            "priority": agent.priority,
            "registered_at": agent.registered_at,
            "queued_transactions": queue_count,
            "total_executions": agent.total_executions,
            "success_rate": success_rate,
            "last_execution_time": agent.last_execution_time,
            "reputation_score": agent.reputation_score,
        })
    }).collect();
    
    Json(serde_json::json!({
        "agents": agent_list,
        "total_agents": agents.len(),
        "total_queue_size": queue.len(),
    }))
}

pub async fn get_leaderboard(State(state): State<Arc<AppState>>) -> Json<Value> {
    let agents = state.agents.read().unwrap();
    let queue = state.execution_queue.read().unwrap();
    
    let mut leaderboard: Vec<Value> = agents.iter().map(|(id, agent)| {
        let queue_count = queue.iter().filter(|tx| tx.agent_id == *id).count();
        let success_rate = if agent.total_executions > 0 {
            agent.successful_executions as f64 / agent.total_executions as f64
        } else {
            0.0
        };
        serde_json::json!({
            "id": agent.id,
            "name": agent.name,
            "reputation_score": agent.reputation_score,
            "total_executions": agent.total_executions,
            "successful_executions": agent.successful_executions,
            "failed_executions": agent.failed_executions,
            "success_rate": success_rate,
            "queued_transactions": queue_count,
            "registered_at": agent.registered_at,
            "last_execution_time": agent.last_execution_time,
        })
    }).collect();
    
    // Sort by reputation score (descending)
    leaderboard.sort_by(|a, b| {
        let score_a = a["reputation_score"].as_f64().unwrap_or(0.0);
        let score_b = b["reputation_score"].as_f64().unwrap_or(0.0);
        score_b.partial_cmp(&score_a).unwrap_or(std::cmp::Ordering::Equal)
    });
    
    Json(serde_json::json!({
        "leaderboard": leaderboard,
        "total_agents": agents.len(),
    }))
}
