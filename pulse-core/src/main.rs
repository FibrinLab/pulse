use axum::{
    routing::{get, post, delete},
    Router,
};
use std::sync::Arc;
use tokio;
use tower_http::{cors::CorsLayer, services::ServeDir};

mod types;
mod api;
mod ai;
mod metrics;
mod watcher;
mod executor;
mod handlers;
mod reputation;
mod llm;
mod webhooks;
mod oracle;
mod contracts;
mod wallet;

use types::AppState;
use watcher::run_watcher;
use executor::run_execution_processor;
use handlers::{
    get_status, get_ai_decisions, toggle_chaos, set_network,
    register_agent, delete_agent, submit_transaction, get_queue_status,
    get_agent_health, check_conflicts, cancel_transaction, list_agents, get_leaderboard,
};

#[tokio::main]
async fn main() {
    println!("Starting PULSE Core...");

    let state = Arc::new(AppState {
        proposal_registry: std::sync::RwLock::new(std::collections::HashMap::new()),
        block_gap_history: std::sync::RwLock::new(std::collections::VecDeque::new()),
        status: std::sync::RwLock::new(types::PulseStatus {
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
            ai_explanation: "Initializing network analysis...".to_string(),
            lag_ms: 0, // Legacy field
        }),
        chaos_mode: std::sync::RwLock::new(false),
        network: std::sync::RwLock::new("devnet".to_string()),
        processed_metachain_blocks: std::sync::RwLock::new(std::collections::HashMap::new()),
        agents: std::sync::RwLock::new(std::collections::HashMap::new()),
        execution_queue: std::sync::RwLock::new(std::collections::BinaryHeap::new()),
        resource_locks: std::sync::RwLock::new(std::collections::HashMap::new()),
        executing_transactions: std::sync::RwLock::new(std::collections::HashMap::new()),
        transaction_statuses: std::sync::RwLock::new(std::collections::HashMap::new()),
        ai_decision_log: std::sync::RwLock::new(std::collections::VecDeque::new()),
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

    // Start API Server with static file serving
    let app = Router::new()
        .route("/status", get(get_status))
        .route("/ai/decisions", get(get_ai_decisions))
        .route("/simulate", post(toggle_chaos))
        .route("/network", post(set_network))
        .route("/agents/register", post(register_agent))
        .route("/agents/:id", delete(delete_agent))
        .route("/agents/:id/execute", post(submit_transaction))
        .route("/agents/:id/queue", get(get_queue_status))
        .route("/agents/:id/health", get(get_agent_health))
        .route("/agents/:id/conflicts", get(check_conflicts))
        .route("/agents/:id/cancel", post(cancel_transaction))
        .route("/agents/leaderboard", get(get_leaderboard))
        .route("/agents", get(list_agents))
        .fallback_service(ServeDir::new("../pulse-web/out"))
        .layer(CorsLayer::permissive())
        .with_state(state);

    // Use PORT environment variable (Render provides this) or default to 8080
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "8080".to_string())
        .parse::<u16>()
        .unwrap_or(8080);
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!("[SERVER] PULSE API listening on http://{}", addr);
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
    println!("[SERVER]   GET  /agents/leaderboard");
    println!("[SERVER]   GET  /agents");
    println!("[SERVER] Initial network: DEVNET");
    axum::serve(listener, app).await.unwrap();
}
