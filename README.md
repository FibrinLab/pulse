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
*   **🚦 Traffic Light API:** Simple `GO` / `STOP` signal for bot integration, enhanced with AI recommendations (`EXECUTE`/`WAIT`/`PAUSE`).
*   **🔥 Chaos Mode:** Simulation tool for demos—inject artificial network latency to test your agent's safety mechanisms.
*   **🖥️ Hacker Dashboard:** A "Kernel Panic" styled CLI/Web interface for visualizing the network's heartbeat and AI predictions.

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

**Legacy Field:**
- `lag_ms`: Deprecated (always 0). Use `block_gap` instead.

---

## 🧪 Simulation (Chaos Mode)

To demonstrate the "Circuit Breaker" functionality without waiting for real network congestion:

```bash
curl -X POST http://localhost:8080/simulate
```

This will artificially increase the block gap, forcing the status to **STOP** and turning the dashboard **RED**.
