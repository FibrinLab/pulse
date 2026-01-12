use axum::{
    extract::State,
    routing::{get, post},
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
    priority: u8,        // 1-10, higher = more priority
}

#[derive(Clone, Debug)]
struct QueuedTransaction {
    agent_id: String,
    transaction_data: String, // JSON string of transaction
    queued_at: u64,          // Unix timestamp in milliseconds
    priority: u8,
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
        self.agent_id == other.agent_id && self.queued_at == other.queued_at
    }
}

impl Eq for QueuedTransaction {}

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
}

#[derive(Deserialize)]
struct NetworkRequest {
    network: String,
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
    });

    // Spawn Background Watcher
    let watcher_state = state.clone();
    tokio::spawn(async move {
        run_watcher(watcher_state).await;
    });

    // Start API Server
    let app = Router::new()
        .route("/status", get(get_status))
        .route("/simulate", post(toggle_chaos))
        .route("/network", post(set_network))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    println!("[SERVER] PULSE API listening on http://0.0.0.0:8080");
    println!("[SERVER] Endpoints: GET /status, POST /simulate, POST /network");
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
    status.ai_recommendation = ai_recommendation;
    status.lag_ms = 0; // Legacy field - deprecated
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
