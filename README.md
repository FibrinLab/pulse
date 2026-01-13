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
*   **💼 MetaMask Integration:** Wallet connection/disconnection for transaction signing in the dashboard.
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
  "priority": 8
}
```

**POST /agents/:id/execute**
Submit a transaction for execution. Supports both simulation mode (transaction_data) and real execution (signed_transaction hex).

```json
{
  "transaction_data": "{...}",  // Optional: for simulation/demo
  "signed_transaction": "0x...", // Optional: pre-signed transaction hex for real execution
  "priority": 8,
  "resources": ["token:USDC", "pool:1"]  // Optional: resource identifiers for conflict detection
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

- **Resource Locking:** Resources are locked during transaction execution to prevent conflicts
- **Conflict Detection:** System detects when multiple agents want to use the same resource
- **Priority System:** Higher priority transactions execute first
- **Health Monitoring:** Track execution success rates, failure counts, and performance metrics per agent

### Transaction Execution Modes

- **Real Execution:** Agents provide pre-signed transaction hex → PULSE broadcasts to MultiversX network
- **Simulation Mode:** No signed transaction provided → PULSE simulates execution (for demos/testing)

### Dashboard Features

- **Tab-based Navigation:** Overview, Charts, Agents, Integration sections
- **Real-time Metrics:** Live updates of block gap, registry size, gap velocity
- **AI Prediction Display:** Visual indicators for predicted gap, congestion probability, and recommendations
- **Agent Management UI:** Register agents, view queue status, submit transactions
- **MetaMask Integration:** Connect/disconnect wallet for transaction signing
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
