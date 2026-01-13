use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque, BinaryHeap},
    sync::RwLock,
    cmp::Ordering,
};

// --- Core Status Types ---

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PulseStatus {
    pub status: String,        // "GO" or "STOP"
    pub block_gap: u64,        // Primary metric: proposed - executed blocks
    pub registry_size: u64,    // Secondary metric: unmatched shard blocks waiting
    pub gap_velocity: f64,     // Rate of change: blocks/second (positive = gap growing)
    pub network_pulse: String, // "STABLE", "WARNING", "CONGESTED"
    pub last_proposed_block: u64,
    pub last_executed_block: u64,
    pub is_chaos_mode: bool,
    pub network: String,       // "devnet", "testnet", or "mainnet"
    // AI Prediction Fields
    pub predicted_block_gap: u64,     // AI predicted gap in 15 seconds
    pub congestion_probability: f64,  // 0.0-1.0 probability of congestion
    pub ai_recommendation: String,    // "EXECUTE", "WAIT", "PAUSE"
    pub ai_explanation: String,       // Natural language explanation of the recommendation (LLM-generated)
    // Legacy field for backward compatibility (deprecated - use block_gap)
    pub lag_ms: i64,
}

// --- Agent System Types ---

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub registered_at: u64, // Unix timestamp
    pub priority: u8,        // 1-10, higher = more priority (can be AI-adjusted)
    // Health metrics
    pub total_executions: u64,
    pub successful_executions: u64,
    pub failed_executions: u64,
    pub last_execution_time: Option<u64>, // Unix timestamp
    // Reputation system
    pub reputation_score: f64, // 0.0 - 100.0 (calculated based on performance)
    // Webhook notifications
    pub webhook_url: Option<String>, // Optional webhook URL for transaction notifications
}

// Transaction status tracking
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum TransactionStatus {
    Queued,
    Executing,
    Completed { tx_hash: String },
    Failed { error: String },
    Expired,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QueuedTransaction {
    pub transaction_id: String,  // Unique ID for this transaction
    pub agent_id: String,
    pub transaction_data: String, // JSON string of transaction (deprecated, use signed_transaction)
    pub signed_transaction: Option<String>, // Pre-signed transaction hex (required for actual execution)
    pub queued_at: u64,          // Unix timestamp in milliseconds
    pub priority: u8,
    pub resources: Vec<String>,  // Resource identifiers (tokens, contracts, etc.)
    // New fields for improvements
    pub status: TransactionStatus,
    pub expires_at: Option<u64>, // Unix timestamp in milliseconds - transaction expires
    pub max_wait_ms: Option<u64>, // Maximum time to wait in queue (ms)
    pub retry_count: u32,        // Number of retry attempts
    pub max_retries: u32,        // Maximum retry attempts (default: 3)
    pub last_retry_at: Option<u64>, // Unix timestamp in milliseconds
}

// For priority queue: higher priority comes first
// BinaryHeap is a max-heap, so we reverse the comparison
impl Ord for QueuedTransaction {
    fn cmp(&self, other: &Self) -> Ordering {
        // Higher priority first
        other.priority.cmp(&self.priority)
            // Then older transactions first (FIFO within same priority)
            .then_with(|| self.queued_at.cmp(&other.queued_at))
            // Then by transaction_id for consistency
            .then_with(|| self.transaction_id.cmp(&other.transaction_id))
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
pub struct DecisionLogEntry {
    pub timestamp: i64,              // Unix timestamp in milliseconds
    pub recommendation: String,      // "EXECUTE", "WAIT", "PAUSE"
    pub predicted_block_gap: u64,
    pub congestion_probability: f64,
    pub block_gap: u64,
    pub gap_velocity: f64,
}

// --- Application State ---

pub struct AppState {
    // Map of BlockHash -> ProposalTimestamp (unix seconds)
    pub proposal_registry: RwLock<HashMap<String, i64>>,
    // History of block gap measurements for velocity calc: (Timestamp, BlockGap)
    pub block_gap_history: RwLock<VecDeque<(i64, u64)>>,
    // Current Status
    pub status: RwLock<PulseStatus>,
    // Chaos Mode Toggle
    pub chaos_mode: RwLock<bool>,
    // Current Network
    pub network: RwLock<String>,
    // Track processed metachain blocks to avoid duplicates
    pub processed_metachain_blocks: RwLock<HashMap<String, u64>>, // hash -> nonce
    // Agent System
    pub agents: RwLock<HashMap<String, Agent>>, // agent_id -> Agent
    pub execution_queue: RwLock<BinaryHeap<QueuedTransaction>>, // Priority queue of transactions (BinaryHeap for O(log n) operations)
    // Multi-Agent Coordination
    pub resource_locks: RwLock<HashMap<String, (String, u64)>>, // resource_id -> (agent_id, locked_at_timestamp_ms)
    pub executing_transactions: RwLock<HashMap<String, QueuedTransaction>>, // transaction_id -> transaction (currently executing)
    pub transaction_statuses: RwLock<HashMap<String, QueuedTransaction>>, // transaction_id -> transaction (for status tracking)
    // AI Decision Log
    pub ai_decision_log: RwLock<VecDeque<DecisionLogEntry>>, // Recent AI decisions (last 50 entries)
}

// --- API Request/Response Types ---

#[derive(Deserialize)]
pub struct NetworkRequest {
    pub network: String,
}

#[derive(Deserialize)]
pub struct AgentRegistrationRequest {
    pub id: String,
    pub name: String,
    pub priority: Option<u8>, // 1-10, defaults to 5
    pub webhook_url: Option<String>, // Optional webhook URL for transaction notifications
}

#[derive(Serialize)]
pub struct AgentRegistrationResponse {
    pub agent_id: String,
    pub status: String,
    pub message: String,
}

#[derive(Deserialize)]
pub struct TransactionRequest {
    pub transaction_data: String, // JSON string of transaction (can be signed transaction hex or JSON)
    pub priority: Option<u8>, // 1-10, defaults to agent's priority
    pub resources: Option<Vec<String>>, // Resource identifiers (tokens, contracts, etc.)
    pub signed_transaction: Option<String>, // Optional: Pre-signed transaction hex (if provided, transaction_data is ignored)
    pub max_wait_ms: Option<u64>, // Optional: Maximum time to wait in queue (ms) - transaction expires after this
    pub max_retries: Option<u32>, // Optional: Maximum retry attempts (default: 3)
}

#[derive(Serialize)]
pub struct TransactionResponse {
    pub transaction_id: String,
    pub status: String,
    pub queue_position: usize,
    pub estimated_wait_ms: u64,
}

#[derive(Serialize)]
pub struct QueueStatusResponse {
    pub agent_id: String,
    pub queue_size: usize,
    pub position: usize,
    pub oldest_transaction_age_ms: u64,
    pub ai_recommendation: String,
    pub execution_paused: bool,
}

#[derive(Serialize)]
pub struct ConflictInfo {
    pub resource: String,
    pub locked_by_agent: String,
}

#[derive(Serialize)]
pub struct AgentHealthResponse {
    pub agent_id: String,
    pub total_executions: u64,
    pub successful_executions: u64,
    pub failed_executions: u64,
    pub success_rate: f64,
    pub last_execution_time: Option<u64>,
}

#[derive(Serialize)]
pub struct ConflictStatusResponse {
    pub transaction_id: String,
    pub has_conflicts: bool,
    pub conflicts: Vec<ConflictInfo>,
}

#[derive(Deserialize)]
pub struct CancelTransactionRequest {
    pub transaction_id: String,
}

#[derive(Serialize)]
pub struct CancelTransactionResponse {
    pub transaction_id: String,
    pub status: String,
    pub message: String,
}

// --- External API Types ---

#[derive(Deserialize, Debug)]
pub struct BlockSummary {
    pub hash: String,
    pub shard: u32,
    pub timestamp: i64,
    pub nonce: u64,
}

#[derive(Deserialize, Debug)]
pub struct MetachainBlockDetails {
    #[serde(default)]
    pub notarizedBlocksHashes: Vec<String>,
    pub timestamp: i64,
}
