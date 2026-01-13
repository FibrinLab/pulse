use axum::{
    extract::{Path, State},
    routing::{get, post, delete},
    Json, Router,
};
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque, hash_map::DefaultHasher},
    sync::{Arc, RwLock},
    time::Duration,
    cmp::Ordering,
    hash::{Hash, Hasher},
};
use tokio::time;
use tower_http::cors::CorsLayer;

// --- Data Structures ---

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PulseStatus {
    status: String,        // "GO" or "STOP"
    block_gap: u64,        // Primary metric: proposed - executed blocks
    registry_size: u64,    // Secondary metric: unmatched shard blocks waiting
    gap_velocity: f64,     // Rate of change: blocks/second (positive = gap growing)
    network_pulse: String, // "STABLE", "WARNING", "CONGESTED"
    last_proposed_block: u64,
    last_executed_block: u64,
    is_chaos_mode: bool,
    network: String,       // "devnet", "testnet", or "mainnet"
    // AI Prediction Fields
    predicted_block_gap: u64,     // AI predicted gap in 15 seconds
    congestion_probability: f64,  // 0.0-1.0 probability of congestion
    ai_recommendation: String,    // "EXECUTE", "WAIT", "PAUSE"
    // Legacy field for backward compatibility (deprecated - use block_gap)
    lag_ms: i64,
}

// --- Agent System Structures ---

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Agent {
    id: String,
    name: String,
    registered_at: u64, // Unix timestamp
    priority: u8,        // 1-10, higher = more priority (can be AI-adjusted)
    // Health metrics
    total_executions: u64,
    successful_executions: u64,
    failed_executions: u64,
    last_execution_time: Option<u64>, // Unix timestamp
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct QueuedTransaction {
    transaction_id: String,  // Unique ID for this transaction
    agent_id: String,
    transaction_data: String, // JSON string of transaction (deprecated, use signed_transaction)
    signed_transaction: Option<String>, // Pre-signed transaction hex (required for actual execution)
    queued_at: u64,          // Unix timestamp in milliseconds
    priority: u8,
    resources: Vec<String>,  // Resource identifiers (tokens, contracts, etc.)
}

// For priority queue: higher priority comes first
impl Ord for QueuedTransaction {
    fn cmp(&self, other: &Self) -> Ordering {
        other.priority.cmp(&self.priority) // Reverse order (higher priority first)
            .then_with(|| self.queued_at.cmp(&other.queued_at))
    }
}

impl PartialOrd for QueuedTransaction {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for QueuedTransaction {
    fn eq(&self, other: &Self) -> bool {
        self.transaction_id == other.transaction_id
    }
}

impl Eq for QueuedTransaction {}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DecisionLogEntry {
    timestamp: i64,              // Unix timestamp in milliseconds
    recommendation: String,      // "EXECUTE", "WAIT", "PAUSE"
    predicted_block_gap: u64,
    congestion_probability: f64,
    block_gap: u64,
    gap_velocity: f64,
}

struct AppState {
    // Map of BlockHash -> ProposalTimestamp (unix seconds)
    proposal_registry: RwLock<HashMap<String, i64>>,
    // History of block gap measurements for velocity calc: (Timestamp, BlockGap)
    block_gap_history: RwLock<VecDeque<(i64, u64)>>,
    // Current Status
    status: RwLock<PulseStatus>,
    // Chaos Mode Toggle
    chaos_mode: RwLock<bool>,
    // Current Network
    network: RwLock<String>,
    // Track processed metachain blocks to avoid duplicates
    processed_metachain_blocks: RwLock<HashMap<String, u64>>, // hash -> nonce
    // Agent System
    agents: RwLock<HashMap<String, Agent>>, // agent_id -> Agent
    execution_queue: RwLock<VecDeque<QueuedTransaction>>, // Priority queue of transactions
    // Multi-Agent Coordination
    resource_locks: RwLock<HashMap<String, String>>, // resource_id -> agent_id (who's using it)
    executing_transactions: RwLock<HashMap<String, QueuedTransaction>>, // transaction_id -> transaction (currently executing)
    // AI Decision Log
    ai_decision_log: RwLock<VecDeque<DecisionLogEntry>>, // Recent AI decisions (last 50 entries)
}

#[derive(Deserialize)]
struct NetworkRequest {
    network: String,
}

#[derive(Deserialize)]
struct AgentRegistrationRequest {
    id: String,
    name: String,
    priority: Option<u8>, // 1-10, defaults to 5
}

#[derive(Serialize)]
struct AgentRegistrationResponse {
    agent_id: String,
    status: String,
    message: String,
}

#[derive(Deserialize)]
struct TransactionRequest {
    transaction_data: String, // JSON string of transaction (can be signed transaction hex or JSON)
    priority: Option<u8>, // 1-10, defaults to agent's priority
    resources: Option<Vec<String>>, // Resource identifiers (tokens, contracts, etc.)
    signed_transaction: Option<String>, // Optional: Pre-signed transaction hex (if provided, transaction_data is ignored)
}

#[derive(Serialize)]
struct TransactionResponse {
    transaction_id: String,
    status: String,
    queue_position: usize,
    estimated_wait_ms: u64,
}

#[derive(Serialize)]
struct QueueStatusResponse {
    agent_id: String,
    queue_size: usize,
    position: usize,
    oldest_transaction_age_ms: u64,
    ai_recommendation: String,
    execution_paused: bool,
}

#[derive(Serialize)]
struct ConflictInfo {
    resource: String,
    locked_by_agent: String,
}

#[derive(Serialize)]
struct AgentHealthResponse {
    agent_id: String,
    total_executions: u64,
    successful_executions: u64,
    failed_executions: u64,
    success_rate: f64,
    last_execution_time: Option<u64>,
}

#[derive(Serialize)]
struct ConflictStatusResponse {
    transaction_id: String,
    has_conflicts: bool,
    conflicts: Vec<ConflictInfo>,
}

#[derive(Deserialize)]
struct CancelTransactionRequest {
    transaction_id: String,
}

#[derive(Serialize)]
struct CancelTransactionResponse {
    transaction_id: String,
    status: String,
    message: String,
}

// --- API Response Structures ---

#[derive(Deserialize, Debug)]
struct BlockSummary {
    hash: String,
    shard: u32,
    timestamp: i64,
    nonce: u64,
}

#[derive(Deserialize, Debug)]
struct MetachainBlockDetails {
    hash: String,
    timestamp: i64,
    #[serde(default)]
    notarizedBlocksHashes: Vec<String>,
}

// --- Main ---

#[tokio::main]
async fn main() {
    println!("Starting PULSE Core...");

    let state = Arc::new(AppState {
        proposal_registry: RwLock::new(HashMap::new()),
        block_gap_history: RwLock::new(VecDeque::new()),
        status: RwLock::new(PulseStatus {
            status: "GO".to_string(),
            block_gap: 0,
            registry_size: 0,
            gap_velocity: 0.0,
            network_pulse: "STABLE".to_string(),
            last_proposed_block: 0,
            last_executed_block: 0,
            is_chaos_mode: false,
            network: "devnet".to_string(),
            predicted_block_gap: 0,
            congestion_probability: 0.0,
            ai_recommendation: "EXECUTE".to_string(),
            lag_ms: 0, // Legacy field
        }),
        chaos_mode: RwLock::new(false),
        network: RwLock::new("devnet".to_string()),
        processed_metachain_blocks: RwLock::new(HashMap::new()),
        agents: RwLock::new(HashMap::new()),
        execution_queue: RwLock::new(VecDeque::new()),
        resource_locks: RwLock::new(HashMap::new()),
        executing_transactions: RwLock::new(HashMap::new()),
        ai_decision_log: RwLock::new(VecDeque::new()),
    });

    // Spawn Background Watcher
    let watcher_state = state.clone();
    tokio::spawn(async move {
        run_watcher(watcher_state).await;
    });

    // Spawn Execution Processor (AI-controlled transaction execution)
    let executor_state = state.clone();
    tokio::spawn(async move {
        run_execution_processor(executor_state).await;
    });

    // Start API Server
    let app = Router::new()
        .route("/status", get(get_status))
        .route("/simulate", post(toggle_chaos))
        .route("/network", post(set_network))
        .route("/agents/register", post(register_agent))
        .route("/agents/:id", delete(delete_agent))
        .route("/agents/:id/execute", post(submit_transaction))
        .route("/agents/:id/queue", get(get_queue_status))
        .route("/agents/:id/health", get(get_agent_health))
        .route("/agents/:id/conflicts", get(check_conflicts))
        .route("/agents/:id/cancel", post(cancel_transaction))
        .route("/agents", get(list_agents))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    println!("[SERVER] PULSE API listening on http://0.0.0.0:8080");
    println!("[SERVER] Endpoints:");
    println!("[SERVER]   GET  /status");
    println!("[SERVER]   GET  /ai/decisions");
    println!("[SERVER]   POST /simulate");
    println!("[SERVER]   POST /network");
    println!("[SERVER]   POST /agents/register");
    println!("[SERVER]   DELETE /agents/:id");
    println!("[SERVER]   POST /agents/:id/execute");
    println!("[SERVER]   GET  /agents/:id/queue");
    println!("[SERVER]   GET  /agents/:id/health");
    println!("[SERVER]   GET  /agents/:id/conflicts");
    println!("[SERVER]   POST /agents/:id/cancel");
    println!("[SERVER]   GET  /agents");
    println!("[SERVER] Initial network: DEVNET");
    axum::serve(listener, app).await.unwrap();
}

// --- Watcher Logic ---

async fn run_watcher(state: Arc<AppState>) {
    let client = Client::new();
    let mut interval = time::interval(Duration::from_millis(1000));
    
    println!("[WATCHER] Started polling loop (1s interval)");

    loop {
        interval.tick().await;

        // Get current network
        let network = state.network.read().unwrap().clone();
        
        // 1. Fetch Latest Blocks
        match fetch_latest_blocks(&client, &network).await {
            Ok(blocks) => {
                if let Some(latest) = blocks.first() {
                    process_blocks(&client, &state, blocks, &network).await;
                }
            }
            Err(e) => eprintln!("[ERROR] Failed to fetch blocks from {}: {}", network, e),
        }
    }
}

fn get_api_base_url(network: &str) -> &str {
    match network {
        "mainnet" => "https://api.multiversx.com",
        "testnet" => "https://testnet-api.multiversx.com",
        _ => "https://devnet-api.multiversx.com",
    }
}

async fn fetch_latest_blocks(client: &Client, network: &str) -> Result<Vec<BlockSummary>, Box<dyn std::error::Error + Send + Sync>> {
    let base_url = get_api_base_url(network);
    let url = format!("{}/blocks?size=10", base_url);
    let resp = client.get(&url).send().await?;
    let blocks: Vec<BlockSummary> = resp.json().await?;
    Ok(blocks)
}

async fn process_blocks(client: &Client, state: &Arc<AppState>, blocks: Vec<BlockSummary>, network: &str) {
    let mut metachain_blocks_to_fetch = Vec::new();
    let mut max_proposed_nonce = 0u64;

    // Scope for locking registry to update proposals
    let registry_size_before: usize;
    {
        let mut registry = state.proposal_registry.write().unwrap();
        registry_size_before = registry.len();
        let mut status = state.status.write().unwrap();
        
        for block in &blocks {
            if block.shard != 4294967295 {
                // Store timestamp if not exists
                registry.entry(block.hash.clone()).or_insert(block.timestamp);
                
                if block.nonce > status.last_proposed_block {
                    status.last_proposed_block = block.nonce;
                    max_proposed_nonce = block.nonce;
                }
            } else {
                metachain_blocks_to_fetch.push(block.hash.clone());
            }
        }
        let registry_size_after = registry.len();
        if registry_size_after > registry_size_before {
            println!("[DIAG] Added {} new shard blocks to registry (total: {})", 
                registry_size_after - registry_size_before, registry_size_after);
        }
    } // Unlock registry

    // Fetch details without holding lock
    let mut metrics_updated = false;
    for hash in metachain_blocks_to_fetch {
        // Check if we've already processed this metachain block
        let already_processed = {
            let processed_blocks = state.processed_metachain_blocks.read().unwrap();
            processed_blocks.contains_key(&hash)
        };
        if already_processed {
            continue; // Skip already processed blocks
        }
        
        if let Ok(details) = fetch_metachain_details(client, &hash, network).await {
            // Lock again to process results
            let mut registry = state.proposal_registry.write().unwrap();
            let notarization_time = details.timestamp;
            let current_time = Utc::now().timestamp();
            
            // Find the block nonce for this metachain block to update status
            let mut metachain_nonce = 0;
            if let Some(b) = blocks.iter().find(|b| b.hash == hash) {
                metachain_nonce = b.nonce;
            }

            let matched_count = details.notarizedBlocksHashes.len();
            let mut matched_lags = Vec::new();
            let mut diagnostic_info = Vec::new();
            
            println!("[DIAG] Metachain block #{}: notarization_time={}, current_time={}, age={}s, notarized_blocks_count={}", 
                metachain_nonce, notarization_time, current_time, current_time - notarization_time, matched_count);
            
            for shard_hash in details.notarizedBlocksHashes {
                if let Some(&proposal_time) = registry.get(&shard_hash) {
                    let lag_seconds = notarization_time - proposal_time;
                    let lag_ms = lag_seconds * 1000;
                    matched_lags.push(lag_ms);
                    diagnostic_info.push((proposal_time, notarization_time, lag_seconds, lag_ms));
                    
                    // Clean up registry
                    registry.remove(&shard_hash);
                }
            }
            let registry_size_after_match = registry.len();
            drop(registry);
            
            // Diagnostic logging
            if !matched_lags.is_empty() {
                println!("[DIAG] Found {} matched shard blocks:", matched_lags.len());
                for (idx, (prop_time, notar_time, lag_sec, lag_ms_val)) in diagnostic_info.iter().enumerate() {
                    println!("[DIAG]   Match {}: proposal={}, notarization={}, lag={}s ({}ms)", 
                        idx + 1, prop_time, notar_time, lag_sec, lag_ms_val);
                }
                let avg_lag_sec = matched_lags.iter().sum::<i64>() as f64 / matched_lags.len() as f64 / 1000.0;
                let min_lag = matched_lags.iter().min().unwrap_or(&0);
                let max_lag = matched_lags.iter().max().unwrap_or(&0);
                println!("[DIAG] Lag stats: min={}ms, max={}ms, avg={:.1}ms ({:.2}s)", 
                    min_lag, max_lag, avg_lag_sec * 1000.0, avg_lag_sec);
            } else {
                println!("[DIAG] WARNING: No matched shard blocks found! Registry size={}", registry_size_after_match);
            }
            
            // Mark this block as processed
            {
                let mut processed = state.processed_metachain_blocks.write().unwrap();
                processed.insert(hash.clone(), metachain_nonce);
                
                // Cleanup old processed blocks (keep last 1000)
                if processed.len() > 1000 {
                    let mut entries: Vec<(String, u64)> = processed.iter().map(|(k, v)| (k.clone(), *v)).collect();
                    entries.sort_by_key(|(_, nonce)| *nonce);
                    let to_remove = entries.len() - 1000;
                    for (hash_to_remove, _) in entries.iter().take(to_remove) {
                        processed.remove(hash_to_remove);
                    }
                }
            }
            
            // Update metrics based on block gap and registry size (not notarization delay)
            {
                let status = state.status.read().unwrap();
                let block_gap = status.last_proposed_block.saturating_sub(metachain_nonce);
                let registry_size = registry_size_after_match as u64;
                drop(status);
                
                update_metrics(state, block_gap, registry_size, metachain_nonce, network);
                metrics_updated = true;
                
                let status = state.status.read().unwrap();
                println!("[{}] Block #{}: Gap={} blocks, Registry={} unmatched, Status={}, Velocity={:.2} blk/s", 
                    network.to_uppercase(),
                    metachain_nonce,
                    status.block_gap,
                    status.registry_size,
                    status.status,
                    status.gap_velocity
                );
            }
            
        } else {
            eprintln!("[{}] Failed to fetch metachain block details: {}", network.to_uppercase(), hash);
        }
    }
    
    // Cleanup old registry entries (older than 5 mins) - run after processing all metachain blocks
    {
        let mut registry = state.proposal_registry.write().unwrap();
        let now = Utc::now().timestamp();
        let before_cleanup = registry.len();
        registry.retain(|_, &mut ts| now - ts < 300);
        let after_cleanup = registry.len();
        if before_cleanup != after_cleanup {
            println!("[{}] Cleaned up {} stale registry entries (before: {}, after: {})", 
                network.to_uppercase(), before_cleanup - after_cleanup, before_cleanup, after_cleanup);
        }
    }
    
    if max_proposed_nonce > 0 {
        let status = state.status.read().unwrap();
        if max_proposed_nonce != status.last_proposed_block {
            // This is handled above, but we can add logging here if needed
        }
    }
}

async fn fetch_metachain_details(client: &Client, hash: &str, network: &str) -> Result<MetachainBlockDetails, Box<dyn std::error::Error + Send + Sync>> {
    let base_url = get_api_base_url(network);
    let url = format!("{}/blocks/{}", base_url, hash);
    let resp = client.get(&url).send().await?;
    let details: MetachainBlockDetails = resp.json().await?;
    Ok(details)
}

// Broadcast a signed transaction to MultiversX network
async fn broadcast_transaction(client: &Client, signed_tx_hex: &str, network: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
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

fn update_metrics(state: &Arc<AppState>, block_gap: u64, registry_size: u64, executed_nonce: u64, network: &str) {
    let chaos = *state.chaos_mode.read().unwrap();
    
    // Chaos Mode: Artificially increase block gap to simulate congestion
    let final_block_gap = if chaos {
        let mut hasher = DefaultHasher::new();
        Utc::now().timestamp_millis().hash(&mut hasher);
        // Chaos mode: add 5-15 blocks to the gap
        let additional_blocks = (hasher.finish() % 10) + 5;
        block_gap + additional_blocks
    } else {
        block_gap
    };

    let mut history = state.block_gap_history.write().unwrap();
    let now = Utc::now().timestamp_millis();
    history.push_back((now, final_block_gap));
    
    // Keep last 30 seconds of history
    while let Some((ts, _)) = history.front() {
        if now - ts > 30000 {
            history.pop_front();
        } else {
            break;
        }
    }

    // Calculate Velocity (Rate of change of block gap: blocks/second)
    let velocity = if history.len() > 2 {
        let (t1, g1) = history.front().unwrap();
        let (t2, g2) = history.back().unwrap();
        let dt_sec = (t2 - t1) as f64 / 1000.0;
        if dt_sec > 0.1 {
            (*g2 as f64 - *g1 as f64) / dt_sec
        } else {
            0.0
        }
    } else {
        0.0
    };

    // AI Prediction: Simple linear regression on block gap history
    let history_clone: VecDeque<(i64, u64)> = history.iter().cloned().collect();
    drop(history); // Release lock before prediction
    let (predicted_gap, congestion_prob, ai_recommendation) = predict_congestion(&history_clone, final_block_gap, velocity, registry_size);

    // Determine Status based on block gap and gap velocity (registry_size is for visualization only)
    // Thresholds: Gap > 10 blocks OR gap velocity > 1.0 blocks/sec = CONGESTED
    let (status_str, pulse_str) = if final_block_gap > 10 || velocity > 1.0 {
        ("STOP", "CONGESTED")
    } else if final_block_gap > 5 || velocity > 0.5 {
        ("WARNING", "WARNING")
    } else {
        ("GO", "STABLE")
    };

    let mut status = state.status.write().unwrap();
    status.block_gap = final_block_gap;
    status.registry_size = registry_size;
    status.gap_velocity = velocity;
    status.status = status_str.to_string();
    status.network_pulse = pulse_str.to_string();
    status.last_executed_block = executed_nonce;
    status.is_chaos_mode = chaos;
    status.network = network.to_string();
    status.predicted_block_gap = predicted_gap;
    status.congestion_probability = congestion_prob;
    status.ai_recommendation = ai_recommendation.clone();
    status.lag_ms = 0; // Legacy field - deprecated
    drop(status);
    
    // Log AI decision
    let mut decision_log = state.ai_decision_log.write().unwrap();
    decision_log.push_back(DecisionLogEntry {
        timestamp: now,
        recommendation: ai_recommendation,
        predicted_block_gap: predicted_gap,
        congestion_probability: congestion_prob,
        block_gap: final_block_gap,
        gap_velocity: velocity,
    });
    
    // Keep last 50 entries
    while decision_log.len() > 50 {
        decision_log.pop_front();
    }
}

// --- AI Prediction Logic ---

/// Predicts future block gap using simple linear regression on gap history
/// Returns: (predicted_block_gap, congestion_probability, ai_recommendation)
/// Note: registry_size parameter is kept for API compatibility but not used in calculations
fn predict_congestion(history: &VecDeque<(i64, u64)>, current_gap: u64, velocity: f64, _registry_size: u64) -> (u64, f64, String) {
    if history.len() < 3 {
        // Not enough data for prediction
        return (current_gap, 0.0, "EXECUTE".to_string());
    }

    // Simple linear regression: predict gap 15 seconds ahead
    // Use the trend (velocity) to extrapolate
    let prediction_horizon_sec = 15.0;
    let predicted_gap = (current_gap as f64 + velocity * prediction_horizon_sec).max(0.0) as u64;
    
    // Calculate congestion probability (0.0 to 1.0)
    // Higher probability if predicted gap is high or velocity is positive (growing)
    // Note: registry_size is excluded - it's unreliable and only used for visualization
    let congestion_prob = {
        let gap_factor = (predicted_gap as f64 / 10.0).min(1.0); // Normalize to 10 blocks threshold
        let velocity_factor = (velocity / 1.0).max(0.0).min(1.0); // Normalize velocity (blocks/sec)
        (gap_factor * 0.6 + velocity_factor * 0.4).min(1.0)
    };
    
    // AI Recommendation based on prediction (using block_gap and velocity only)
    let ai_recommendation = if predicted_gap > 10 || congestion_prob > 0.7 || velocity > 1.0 {
        "PAUSE".to_string()
    } else if predicted_gap > 5 || congestion_prob > 0.4 || velocity > 0.5 {
        "WAIT".to_string()
    } else {
        "EXECUTE".to_string()
    };
    
    (predicted_gap, congestion_prob, ai_recommendation)
}

// --- API Handlers ---

async fn get_status(State(state): State<Arc<AppState>>) -> Json<PulseStatus> {
    let mut status = state.status.read().unwrap().clone();
    // Ensure network is always up to date
    status.network = state.network.read().unwrap().clone();
    Json(status)
}

async fn get_ai_decisions(State(state): State<Arc<AppState>>) -> Json<Value> {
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

async fn toggle_chaos(State(state): State<Arc<AppState>>) -> Json<Value> {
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

async fn set_network(State(state): State<Arc<AppState>>, Json(req): Json<NetworkRequest>) -> Json<Value> {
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

async fn register_agent(State(state): State<Arc<AppState>>, Json(req): Json<AgentRegistrationRequest>) -> Json<AgentRegistrationResponse> {
    let priority = req.priority.unwrap_or(5).min(10).max(1);
    let now = Utc::now().timestamp() as u64;
    
    let agent = Agent {
        id: req.id.clone(),
        name: req.name.clone(),
        registered_at: now,
        priority,
        total_executions: 0,
        successful_executions: 0,
        failed_executions: 0,
        last_execution_time: None,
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

async fn delete_agent(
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
        let initial_size = queue.len();
        let mut new_queue = VecDeque::new();
        for tx in queue.iter() {
            if tx.agent_id != agent_id {
                new_queue.push_back(tx.clone());
            }
        }
        let removed_count = initial_size - new_queue.len();
        *queue = new_queue;
        if removed_count > 0 {
            println!("[AGENT] Removed {} queued transactions for agent '{}'", removed_count, agent_id);
        }
    }
    
    // Clean up resource locks held by this agent
    {
        let mut locks = state.resource_locks.write().unwrap();
        let resources_to_remove: Vec<String> = locks.iter()
            .filter(|(_, agent)| *agent == &agent_id)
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

async fn submit_transaction(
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
            .filter(|r| locks.contains_key(*r))
            .cloned()
            .collect()
    };
    
    // Add to queue
    let now = Utc::now().timestamp_millis() as u64;
    let transaction = QueuedTransaction {
        transaction_id: transaction_id.clone(),
        agent_id: agent_id.clone(),
        transaction_data: req.transaction_data.clone(), // Keep for backward compatibility
        signed_transaction: req.signed_transaction.clone(),
        queued_at: now,
        priority,
        resources: resources.clone(),
    };
    
    let mut queue = state.execution_queue.write().unwrap();
    queue.push_back(transaction);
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

async fn get_queue_status(Path(agent_id): Path<String>, State(state): State<Arc<AppState>>) -> Result<Json<QueueStatusResponse>, Json<Value>> {
    // Check if agent exists
    let agents = state.agents.read().unwrap();
    agents.get(&agent_id).ok_or_else(|| {
        Json(serde_json::json!({ "error": format!("Agent '{}' not found", agent_id) }))
    })?;
    drop(agents);
    
    let queue = state.execution_queue.read().unwrap();
    let status = state.status.read().unwrap();
    
    // Count transactions for this agent
    let agent_transactions: Vec<&QueuedTransaction> = queue.iter()
        .filter(|tx| tx.agent_id == agent_id)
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

async fn get_agent_health(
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

async fn check_conflicts(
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
    let agent_transactions: Vec<&QueuedTransaction> = queue.iter()
        .filter(|tx| tx.agent_id == agent_id)
        .collect();
    
    let queue_count = agent_transactions.len();
    let mut all_conflicts: Vec<ConflictInfo> = Vec::new();
    for tx in agent_transactions {
        for resource in &tx.resources {
            if let Some(locked_by) = locks.get(resource) {
                if *locked_by != agent_id {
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

async fn cancel_transaction(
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
    
    // Remove transaction from queue (rebuild queue without the specified transaction)
    let mut new_queue = VecDeque::new();
    let mut found = false;
    for tx in queue.iter() {
        if tx.transaction_id == transaction_id && tx.agent_id == agent_id {
            found = true;
            // Skip this transaction (don't add to new_queue)
        } else {
            new_queue.push_back(tx.clone());
        }
    }
    
    if found {
        *queue = new_queue;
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

async fn list_agents(State(state): State<Arc<AppState>>) -> Json<Value> {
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
        })
    }).collect();
    
    Json(serde_json::json!({
        "agents": agent_list,
        "total_agents": agents.len(),
        "total_queue_size": queue.len(),
    }))
}

// --- Execution Processor (AI-Controlled) ---

async fn run_execution_processor(state: Arc<AppState>) {
    let mut interval = time::interval(Duration::from_millis(500)); // Check every 500ms
    println!("[EXECUTOR] Started AI-controlled execution processor (500ms interval)");
    println!("[EXECUTOR] Transaction execution: Real (if signed_transaction provided) or Simulated (for demo)");
    
    loop {
        interval.tick().await;
        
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
            // Find next transaction without conflicts
            let next_transaction = {
                let mut queue = state.execution_queue.write().unwrap();
                let locks = state.resource_locks.read().unwrap();
                
                // Find first transaction without resource conflicts by iterating
                let mut found_tx: Option<QueuedTransaction> = None;
                let mut found_idx: Option<usize> = None;
                
                for (idx, tx) in queue.iter().enumerate() {
                    // Check if all resources are available
                    let has_conflicts = tx.resources.iter().any(|r| {
                        locks.contains_key(r) && locks.get(r) != Some(&tx.agent_id)
                    });
                    
                    if !has_conflicts {
                        found_tx = Some(tx.clone());
                        found_idx = Some(idx);
                        break;
                    }
                }
                
                // Remove the found transaction by rebuilding queue (VecDeque limitation)
                if let (Some(tx), Some(idx)) = (found_tx, found_idx) {
                    let mut new_queue = VecDeque::new();
                    for (i, item) in queue.iter().enumerate() {
                        if i != idx {
                            new_queue.push_back(item.clone());
                        }
                    }
                    *queue = new_queue;
                    Some(tx)
                } else {
                    None
                }
            };
            
            if let Some(tx) = next_transaction {
                // Lock resources
                {
                    let mut locks = state.resource_locks.write().unwrap();
                    for resource in &tx.resources {
                        locks.insert(resource.clone(), tx.agent_id.clone());
                    }
                }
                
                // Mark as executing
                {
                    let mut executing = state.executing_transactions.write().unwrap();
                    executing.insert(tx.transaction_id.clone(), tx.clone());
                }
                
                println!("[EXECUTOR] Executing transaction {} from agent '{}' (priority: {}, resources: {:?})", 
                    tx.transaction_id, tx.agent_id, tx.priority, tx.resources);
                
                // Actually execute the transaction if signed_transaction is provided
                let execution_success = if let Some(signed_tx) = &tx.signed_transaction {
                    let network = state.network.read().unwrap().clone();
                    let client = Client::new();
                    match broadcast_transaction(&client, signed_tx, &network).await {
                        Ok(tx_hash) => {
                            println!("[EXECUTOR] Transaction {} broadcast successfully! Hash: {}", tx.transaction_id, tx_hash);
                            true
                        }
                        Err(e) => {
                            eprintln!("[EXECUTOR] Failed to broadcast transaction {}: {}", tx.transaction_id, e);
                            false
                        }
                    }
                } else {
                    // No signed transaction provided - simulate execution (for demo/development)
                    println!("[EXECUTOR] No signed transaction provided for {}, simulating execution", tx.transaction_id);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    true // Simulated success
                };
                
                // Update agent health metrics
                {
                    let mut agents = state.agents.write().unwrap();
                    if let Some(agent) = agents.get_mut(&tx.agent_id) {
                        agent.total_executions += 1;
                        if execution_success {
                            agent.successful_executions += 1;
                        } else {
                            agent.failed_executions += 1;
                        }
                        agent.last_execution_time = Some(Utc::now().timestamp() as u64);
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
                // No conflict-free transactions available, skip this cycle
                break;
            }
        }
        
        if executed_count > 0 {
            println!("[EXECUTOR] Executed {} transactions this cycle", executed_count);
        }
    }
}
