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
    collections::{HashMap, VecDeque},
    sync::{Arc, RwLock},
    time::Duration,
};
use tokio::time;
use tower_http::cors::CorsLayer;

// --- Data Structures ---

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PulseStatus {
    status: String,        // "GO" or "STOP"
    lag_ms: i64,
    velocity_ms_per_s: f64,
    network_pulse: String, // "STABLE", "WARNING", "CONGESTED"
    last_proposed_block: u64,
    last_executed_block: u64,
    is_chaos_mode: bool,
}

struct AppState {
    // Map of BlockHash -> ProposalTimestamp (unix seconds)
    proposal_registry: RwLock<HashMap<String, i64>>,
    // History of lag measurements for velocity calc: (Timestamp, LagMs)
    lag_history: RwLock<VecDeque<(i64, i64)>>,
    // Current Status
    status: RwLock<PulseStatus>,
    // Chaos Mode Toggle
    chaos_mode: RwLock<bool>,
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
        lag_history: RwLock::new(VecDeque::new()),
        status: RwLock::new(PulseStatus {
            status: "GO".to_string(),
            lag_ms: 0,
            velocity_ms_per_s: 0.0,
            network_pulse: "STABLE".to_string(),
            last_proposed_block: 0,
            last_executed_block: 0,
            is_chaos_mode: false,
        }),
        chaos_mode: RwLock::new(false),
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
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    println!("PULSE API listening on http://0.0.0.0:8080");
    axum::serve(listener, app).await.unwrap();
}

// --- Watcher Logic ---

async fn run_watcher(state: Arc<AppState>) {
    let client = Client::new();
    let mut interval = time::interval(Duration::from_millis(1000));

    loop {
        interval.tick().await;

        // 1. Fetch Latest Blocks
        match fetch_latest_blocks(&client).await {
            Ok(blocks) => {
                process_blocks(&client, &state, blocks).await;
            }
            Err(e) => eprintln!("Error fetching blocks: {}", e),
        }
    }
}

async fn fetch_latest_blocks(client: &Client) -> Result<Vec<BlockSummary>, Box<dyn std::error::Error + Send + Sync>> {
    let url = "https://devnet-api.multiversx.com/blocks?size=10";
    let resp = client.get(url).send().await?;
    let blocks: Vec<BlockSummary> = resp.json().await?;
    Ok(blocks)
}

async fn process_blocks(client: &Client, state: &Arc<AppState>, blocks: Vec<BlockSummary>) {
    let mut metachain_blocks_to_fetch = Vec::new();

    // Scope for locking registry to update proposals
    {
        let mut registry = state.proposal_registry.write().unwrap();
        let mut status = state.status.write().unwrap();
        
        for block in &blocks {
            if block.shard != 4294967295 {
                // Store timestamp if not exists
                registry.entry(block.hash.clone()).or_insert(block.timestamp);
                
                if block.nonce > status.last_proposed_block {
                    status.last_proposed_block = block.nonce;
                }
            } else {
                metachain_blocks_to_fetch.push(block.hash.clone());
            }
        }
    } // Unlock registry

    // Fetch details without holding lock
    for hash in metachain_blocks_to_fetch {
        if let Ok(details) = fetch_metachain_details(client, &hash).await {
            // Lock again to process results
            let mut registry = state.proposal_registry.write().unwrap();
            let notarization_time = details.timestamp;
            
            // Find the block nonce for this metachain block to update status
            let mut metachain_nonce = 0;
            if let Some(b) = blocks.iter().find(|b| b.hash == hash) {
                metachain_nonce = b.nonce;
            }

            for shard_hash in details.notarizedBlocksHashes {
                if let Some(&proposal_time) = registry.get(&shard_hash) {
                    let lag = notarization_time - proposal_time;
                    let lag_ms = lag * 1000;
                    
                    update_metrics(state, lag_ms, metachain_nonce);
                    
                    // Clean up registry
                    registry.remove(&shard_hash);
                }
            }
            
            // Cleanup old registry entries (older than 5 mins)
            let now = Utc::now().timestamp();
            registry.retain(|_, &mut ts| now - ts < 300);
        }
    }
}

async fn fetch_metachain_details(client: &Client, hash: &str) -> Result<MetachainBlockDetails, Box<dyn std::error::Error + Send + Sync>> {
    let url = format!("https://devnet-api.multiversx.com/blocks/{}", hash);
    let resp = client.get(&url).send().await?;
    let details: MetachainBlockDetails = resp.json().await?;
    Ok(details)
}

fn update_metrics(state: &Arc<AppState>, raw_lag_ms: i64, executed_nonce: u64) {
    let chaos = *state.chaos_mode.read().unwrap();
    let final_lag = if chaos { 
        // Chaos Mode: Random high lag (1500ms - 5000ms)
        let r = (Utc::now().timestamp_millis() % 3500) + 1500;
        r
    } else {
        raw_lag_ms.max(0)
    };

    let mut history = state.lag_history.write().unwrap();
    let now = Utc::now().timestamp_millis();
    history.push_back((now, final_lag));
    
    // Keep last 10 seconds of history
    while let Some((ts, _)) = history.front() {
        if now - ts > 10000 {
            history.pop_front();
        } else {
            break;
        }
    }

    // Calculate Velocity (Slope of lag over time)
    let velocity = if history.len() > 2 {
        let (t1, l1) = history.front().unwrap();
        let (t2, l2) = history.back().unwrap();
        let dt_sec = (t2 - t1) as f64 / 1000.0;
        if dt_sec > 0.1 {
            (l2 - l1) as f64 / dt_sec
        } else {
            0.0
        }
    } else {
        0.0
    };

    // Determine Status
    let (status_str, pulse_str) = if final_lag > 2000 {
        ("STOP", "CONGESTED")
    } else if final_lag > 1000 || velocity > 500.0 {
        ("WARNING", "WARNING")
    } else {
        ("GO", "STABLE")
    };

    let mut status = state.status.write().unwrap();
    status.lag_ms = final_lag;
    status.velocity_ms_per_s = velocity;
    status.status = status_str.to_string();
    status.network_pulse = pulse_str.to_string();
    status.last_executed_block = executed_nonce;
    status.is_chaos_mode = chaos;
}

// --- API Handlers ---

async fn get_status(State(state): State<Arc<AppState>>) -> Json<PulseStatus> {
    let status = state.status.read().unwrap().clone();
    Json(status)
}

async fn toggle_chaos(State(state): State<Arc<AppState>>) -> Json<Value> {
    let mut chaos = state.chaos_mode.write().unwrap();
    *chaos = !*chaos;
    Json(serde_json::json!({ "chaos_mode": *chaos }))
}
