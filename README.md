# PULSE: Latency-Aware Orchestrator for Autonomous Agents
> **MultiversX "Battle of Nodes: A New Dawn" Hackathon Entry**

![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)
![Status: Beta](https://img.shields.io/badge/Status-Beta-red.svg)

**Pulse** is a safety valve for high-frequency agents operating on the MultiversX **Supernova** network. It monitors the decoupling between **Consensus** (Block Proposal) and **Execution** (Notarization) to prevent agents from acting on stale state during periods of network backpressure.

---

## 🚀 Features

*   **⚡ Real-Time Block Gap Monitor:** Tracks the difference between proposed blocks and executed blocks, providing a clear indicator of network backpressure.
*   **🤖 AI-Powered Predictions:** Machine learning model predicts network congestion 15 seconds ahead with probability scores.
*   **🔮 Gap Velocity:** Tracks the rate of change of the block gap (blocks/second) to predict congestion trends.
*   **🚦 Traffic Light API:** Simple `GO` / `WARNING` / `STOP` signal for bot integration, enhanced with AI recommendations (`EXECUTE`/`WAIT`/`PAUSE`).
*   **🤖 Agent Execution Gateway:** Register agents, submit transactions to an AI-controlled execution queue with automatic throttling based on network conditions.
*   **🔒 Multi-Agent Coordination:** Resource locking, conflict detection, and agent health monitoring to coordinate multiple agents safely.
*   **📡 Transaction Execution:** Real transaction broadcasting to MultiversX network with pre-signed transaction support.
*   **🔥 Chaos Mode:** Simulation tool for demos—inject artificial network latency to test your agent's safety mechanisms.
*   **🖥️ Hacker Dashboard:** A "Kernel Panic" styled CLI/Web interface with tab-based navigation for monitoring network status, metrics, charts, and agent management.

---

## 🏗️ Architecture

### 1. The Watcher (Rust Backend)
A high-performance background service that polls the MultiversX Devnet/Shadow Fork. It matches `Proposed` blocks from Shards (0, 1, 2) with their `Notarized` headers in the Metachain.

*   **Stack:** Rust, Tokio, Axum
*   **Port:** `8080`

### 2. The Visualizer (Next.js Frontend)
A minimalist, typewriter-styled dashboard for human operators.

*   **Stack:** Next.js 14, Tailwind CSS, Recharts
*   **Port:** `3000`

---

## 🛠️ Quick Start

### Prerequisites
*   Rust (`cargo`)
*   Node.js & npm

### 1. Start the Pulse Core (Backend)
```bash
cd pulse-core
cargo run
# API will be available at http://localhost:8080/status
```

### 2. Start the Dashboard (Frontend)
```bash
cd pulse-web
npm install
npm run dev
# Dashboard at http://localhost:3000
```

---

## 🔌 Integration (For Bot Builders)

Protect your agent with AI-powered predictions:

```python
import requests

def check_pulse():
    status = requests.get("http://localhost:8080/status").json()
    
    # Use AI recommendation for proactive decisions
    if status['ai_recommendation'] == "PAUSE":
        raise Exception(f"AI predicts congestion! Predicted gap: {status['predicted_block_gap']} blocks")
    elif status['ai_recommendation'] == "WAIT":
        print(f"AI suggests waiting. Congestion probability: {status['congestion_probability']*100:.1f}%")
    
    # Fallback to status check
    if status['status'] == "STOP":
        raise Exception(f"Network Congested! Block Gap: {status['block_gap']} blocks, Registry: {status['registry_size']} unmatched")
    
    return status

# In your trading loop:
check_pulse()
execute_trade()
```

### API Response Fields

The `/status` endpoint returns:

```json
{
  "status": "GO" | "STOP" | "WARNING",
  "block_gap": 1,
  "registry_size": 5,
  "gap_velocity": 0.2,
  "network_pulse": "STABLE",
  "last_proposed_block": 10050,
  "last_executed_block": 10049,
  "is_chaos_mode": false,
  "network": "devnet",
  "predicted_block_gap": 4,
  "congestion_probability": 0.15,
  "ai_recommendation": "EXECUTE",
  "ai_explanation": "Network conditions are optimal for execution...",
  "lag_ms": 0
}
```

**Core Metrics:**
- `block_gap`: Difference between proposed and executed blocks (primary congestion indicator)
- `registry_size`: Number of unmatched shard blocks waiting for notarization (secondary indicator)
- `gap_velocity`: Rate of change of block gap in blocks/second (positive = gap growing)

**AI Fields:**
- `predicted_block_gap`: Predicted block gap 15 seconds into the future
- `congestion_probability`: 0.0-1.0 probability of congestion
- `ai_recommendation`: `"EXECUTE"`, `"WAIT"`, or `"PAUSE"` based on predictions
- `ai_explanation`: Natural language explanation of the recommendation (LLM-generated, requires OPENAI_API_KEY)

---

## 🤖 Agent Execution Gateway

PULSE provides an AI-controlled execution gateway for autonomous agents. Agents can register, submit transactions to a queue, and PULSE will execute them based on AI predictions of network conditions.

### Agent API Endpoints

**POST /agents/register**
Register a new agent with PULSE.

```json
{
  "id": "arbitrage_bot_1",
  "name": "Arbitrage Bot",
  "priority": 8,
  "webhook_url": "https://your-agent.com/webhook"  // Optional: webhook URL for transaction notifications
}
```

**POST /agents/:id/execute**
Submit a transaction for execution. Supports both simulation mode (transaction_data) and real execution (signed_transaction hex).

```json
{
  "transaction_data": "{...}",  // Optional: for simulation/demo
  "signed_transaction": "0x...", // Optional: pre-signed transaction hex for real execution
  "priority": 8,
  "resources": ["token:USDC", "pool:1"],  // Optional: resource identifiers for conflict detection
  "max_wait_ms": 60000,  // Optional: maximum time to wait in queue (ms) - transaction expires after this
  "max_retries": 3  // Optional: maximum retry attempts for failed transactions (default: 3)
}
```

**GET /agents/:id/queue**
Get queue status for an agent (queue size, position, AI recommendation, execution status).

**GET /agents/:id/health**
Get agent health metrics (total executions, successful executions, failed executions, success rate, last execution time).

**GET /agents/:id/conflicts**
Check for resource conflicts for an agent's queued transactions.

**GET /agents**
List all registered agents with queue statistics and health metrics.

**GET /agents/leaderboard**
Get agent leaderboard ranked by reputation score with performance metrics.

**DELETE /agents/:id**
Delete an agent and clean up all associated resources (queued transactions, resource locks).

**POST /agents/:id/cancel**
Cancel a queued transaction by transaction ID.

### How It Works

1. **Agent Registration:** Agents register with PULSE using the `/agents/register` endpoint
2. **Transaction Submission:** Agents submit transactions via `/agents/:id/execute`
   - For real execution: Provide `signed_transaction` hex (agents sign using MultiversX SDK)
   - For simulation/demo: Provide `transaction_data` JSON
3. **Resource Tracking:** Agents can specify `resources` to enable conflict detection
4. **AI Evaluation:** PULSE's AI processor evaluates network conditions every 500ms
5. **Execution Control:** Transactions are executed automatically when `ai_recommendation == "EXECUTE"` and network status is not `STOP`
6. **Automatic Throttling:** Execution pauses automatically during predicted congestion (`PAUSE`/`WAIT` recommendations)
7. **Conflict Resolution:** Execution processor skips transactions with resource conflicts
8. **Transaction Broadcasting:** Real transactions are broadcast to MultiversX network API
9. **Health Tracking:** Success/failure tracked in agent health metrics

### Multi-Agent Coordination

- **Resource Locking:** Resources are locked during transaction execution to prevent conflicts (with 60s timeout to prevent deadlocks)
- **Conflict Detection:** System detects when multiple agents want to use the same resource
- **Priority Queue:** Uses efficient BinaryHeap data structure for O(log n) priority-based transaction processing
- **Health Monitoring:** Track execution success rates, failure counts, and performance metrics per agent
- **Reputation System:** Agents are ranked by performance (success rate, volume, uptime)

### Transaction Execution Modes

- **Real Execution:** Agents provide pre-signed transaction hex → PULSE broadcasts to MultiversX network
- **Simulation Mode:** No signed transaction provided → PULSE simulates execution (for demos/testing)

### Advanced Features

- **Transaction Expiration:** Transactions can expire after a configurable `max_wait_ms` timeout
- **Retry Logic:** Failed transactions are automatically retried with exponential backoff (configurable `max_retries`)
- **Status Tracking:** Comprehensive transaction status tracking (Queued, Executing, Completed, Failed, Expired, Cancelled)
- **Webhook Notifications:** Optional webhook URLs for real-time transaction status updates (completed/failed/expired)
- **Resource Lock Timeouts:** Automatic cleanup of expired resource locks (60s timeout) to prevent deadlocks
- **Priority Queue:** Efficient BinaryHeap-based queue for O(log n) insertion and removal

### Dashboard Features

- **Tab-based Navigation:** Overview, Charts, Agents, Leaderboard, Integration sections
- **Real-time Metrics:** Live updates of block gap, registry size, gap velocity
- **AI Prediction Display:** Visual indicators for predicted gap, congestion probability, and recommendations with LLM-generated explanations
- **Agent Management UI:** Register agents, view queue status, submit transactions, delete agents
- **Agent Leaderboard:** Ranked list of agents by reputation score with performance metrics
- **Color-coded Status:** Visual indicators for network status (GO=green, WARNING=yellow, STOP=red)
- **Live Charts:** Registry size visualization over time

**Legacy Field:**
- `lag_ms`: Deprecated (always 0). Use `block_gap` instead.

---

## 🧪 Simulation (Chaos Mode)

To demonstrate the "Circuit Breaker" functionality without waiting for real network congestion:

```bash
curl -X POST http://localhost:8080/simulate
```

This will artificially increase the block gap, forcing the status to **STOP** and turning the dashboard **RED**.

---

## 🔗 Smart Contract Integration

PULSE includes onchain Oracle and Conditional Execution smart contracts for trustless access to network metrics and conditional transaction execution.

### Deployed Contracts (Devnet)

- **Oracle Contract**: `erd1qqqqqqqqqqqqqpgqftmh80awu5y7prml5uy7qexykp3k8n9wd8ssj7hsk6`
  - Stores network metrics onchain (block gap, registry size, gap velocity, AI recommendation)
  - Updated automatically by PULSE backend (when wallet configured)

- **Conditional Execution Contract**: `erd1qqqqqqqqqqqqqpgq6p9drr32enejy9s4hqxdxqt3quafxcaxd8ssrhpnnl`
  - Enables agents to set execution conditions based on Oracle metrics
  - Supports conditional transaction execution

### Backend Integration

The PULSE backend includes integration modules for smart contract interaction:

- **Oracle Integration** (`pulse-core/src/oracle.rs`): Functions to query and update Oracle contract
- **Contract Addresses** (`pulse-core/src/contracts.rs`): Network-aware contract address configuration
- **Wallet Integration** (`pulse-core/src/wallet.rs`): Wallet/PEM file support for transaction signing

#### Environment Variables (Optional)

To enable automatic Oracle contract updates, configure the following environment variables:

```bash
# Oracle wallet configuration (for updating Oracle contract)
export ORACLE_WALLET_PEM="/path/to/wallet.pem"      # Path to PEM wallet file
export ORACLE_WALLET_ADDRESS="erd1..."              # Wallet address (Bech32)
```

**Note:** Without wallet configuration, the backend will monitor and provide metrics via API, but will not update the onchain Oracle contract. Oracle updates require wallet/PEM file integration for transaction signing.

#### Automatic Oracle Updates

When wallet is configured, the backend automatically updates the Oracle contract after each metrics calculation cycle. Updates include:
- Block gap
- Registry size
- Gap velocity (fixed-point: velocity * 10000)
- AI recommendation (0=EXECUTE, 1=WAIT, 2=PAUSE)

For detailed contract documentation, see [`pulse-contracts/README.md`](pulse-contracts/README.md).



@ Akanimoh Osutuk