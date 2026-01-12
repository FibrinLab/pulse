# PULSE: Latency-Aware Orchestrator for Autonomous Agents
> **MultiversX "Battle of Nodes: A New Dawn" Hackathon Entry**

![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)
![Status: Beta](https://img.shields.io/badge/Status-Beta-red.svg)

**Pulse** is a safety valve for high-frequency agents operating on the MultiversX **Supernova** network. It monitors the decoupling between **Consensus** (Block Proposal) and **Execution** (Notarization) to prevent agents from acting on stale state during periods of network backpressure.

---

## 🚀 Features

*   **⚡ Real-Time Lag Monitor:** Tracks the exact millisecond delay between a transaction being *agreed upon* and it being *executed*.
*   **🔮 Predictive Velocity:** Uses a derivative algorithm to warn agents *before* congestion hits critical levels.
*   **🚦 Traffic Light API:** Simple `GO` / `STOP` signal for bot integration.
*   **🔥 Chaos Mode:** Simulation tool for demos—inject artificial network latency to test your agent's safety mechanisms.
*   **🖥️ Hacker Dashboard:** A "Kernel Panic" styled CLI/Web interface for visualizing the network's heartbeat.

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

Protect your agent with 3 lines of code:

```python
import requests

def check_pulse():
    status = requests.get("http://localhost:8080/status").json()
    if status['status'] == "STOP":
        raise Exception(f"Network Congested! Lag: {status['lag_ms']}ms")

# In your trading loop:
check_pulse()
execute_trade()
```

---

## 🧪 Simulation (Chaos Mode)

To demonstrate the "Circuit Breaker" functionality without waiting for real network congestion:

```bash
curl -X POST http://localhost:8080/simulate
```

This will artificially spike the reported lag to >2000ms, forcing the status to **STOP** and turning the dashboard **RED**.
