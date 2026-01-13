# PULSE: Latency-Aware Orchestrator for Autonomous Agents
## MultiversX "Battle of Nodes: A New Dawn" Hackathon Entry

**Tagline:** A safety valve for high-frequency agents operating on the Supernova network.

---

## 1. The Problem: "The Execution Gap"
The **Supernova** upgrade decouples consensus from execution. While this enables sub-second block times, it introduces a variable **Execution Lag**.
*   **Consensus** happens at $T_0$ (Block Proposed).
*   **Execution** happens at $T_0 + \Delta$ (Results Notarized).
*   Under heavy load, the protocol applies **Backpressure**, causing $\Delta$ to increase.

**The Risk:** Autonomous agents (trading bots, arbitrageurs, liquidators) reacting solely to *Consensus* events might act on stale *Execution* state. An agent trying to liquidate a position based on Block $N$ might fail if the state updates from Block $N-1$ haven't actually executed yet.

## 2. The Solution: PULSE
**Pulse** is a lightweight "Sidecar" infrastructure tool that sits between your Agent and the Network. It monitors the network's "Heartbeat" (Consensus) vs. its "Pulse" (Execution) in real-time.

It exposes a simple local API that acts as a **Circuit Breaker**.

### Core Features
1.  **Block Gap Monitor:** Real-time tracking of the difference between proposed blocks and executed blocks, providing a clear indicator of network backpressure.
2.  **Registry Size Tracking:** Monitors the number of unmatched shard blocks waiting for notarization, serving as a secondary congestion indicator.
3.  **AI-Powered Predictions:** Machine learning model predicts network congestion 15 seconds ahead with probability scores and recommendations (`EXECUTE`/`WAIT`/`PAUSE`).
4.  **Gap Velocity:** Calculates the *rate of change* of the block gap (blocks/second). If the gap is growing, Pulse warns agents *before* the critical threshold is breached.
5.  **Traffic Light API:** Agents query Pulse before acting.
    *   `GO`: Execution is keeping up with Consensus. Safe to trade.
    *   `WARNING`: Moderate backpressure detected.
    *   `STOP`: Backpressure detected (Block Gap > 10 blocks or Gap Velocity > 1.0 blocks/sec). Pause operations.
6.  **Agent Execution Gateway:** Register agents, submit transactions to an AI-controlled execution queue with automatic throttling based on network conditions.
7.  **Multi-Agent Coordination:** Resource locking, conflict detection, and agent health monitoring to coordinate multiple agents safely.
8.  **Transaction Execution:** Real transaction broadcasting to MultiversX network with pre-signed transaction support.
9.  **"Chaos Mode" (Demo Feature):** A simulation toggle that artificially increases the block gap, allowing judges to verify the "Circuit Breaker" functionality instantly, even if the real network is stable.
10. **Hacker Dashboard:** A minimalist, typewriter-styled web dashboard (Next.js) with tab-based navigation, agent management, and MetaMask wallet integration.

---

## 3. Architecture

### A. The Watcher (Rust Backend)
*   **Tech:** Rust (`tokio`, `reqwest`, `axum`).
*   **Role:** High-performance background process.
*   **Logic:**
    *   Polls the MultiversX Devnet/Shadow Fork API.
    *   Tracks `Latest Proposed Block` vs `Latest Notarized Block`.
    *   **Metrics:** Calculates `Block_Gap` (proposed - executed blocks), `Registry_Size` (unmatched blocks), and `Gap_Velocity` (blocks/second).
    *   **Simulation:** Listens for "Chaos" triggers to override real data.
    *   Exposes a fast JSON API at `http://localhost:8080`.

### API Endpoints

**GET /status**
Returns current network status and metrics.

**Response:**
```json
{
  "status": "GO",           // "GO", "WARNING", or "STOP"
  "block_gap": 1,           // Proposed blocks - Executed blocks
  "registry_size": 5,       // Unmatched shard blocks waiting
  "gap_velocity": 0.2,      // Rate of change (blocks/second)
  "network_pulse": "STABLE", // "STABLE", "WARNING", "CONGESTED"
  "last_proposed_block": 10050,
  "last_executed_block": 10049,
  "is_chaos_mode": false,
  "network": "devnet",
  "predicted_block_gap": 4,
  "congestion_probability": 0.15,
  "ai_recommendation": "EXECUTE"
}
```

**POST /simulate**
Toggle Chaos Mode (artificial latency injection for demos).

**POST /network**
Switch monitoring network (devnet/testnet/mainnet).

**POST /agents/register**
Register a new agent with PULSE.

**POST /agents/:id/execute**
Submit a transaction for execution (supports pre-signed transaction hex for real execution).

**GET /agents/:id/queue**
Get queue status for an agent.

**GET /agents/:id/health**
Get agent health metrics (execution counts, success rate).

**GET /agents/:id/conflicts**
Check for resource conflicts for an agent's queued transactions.

**GET /agents**
List all registered agents and queue statistics.

### B. The Visualizer (Next.js Frontend)
*   **Tech:** Next.js 14 (App Router), Tailwind CSS, Recharts.
*   **Design:** Black & White, Monospace/Typewriter font, "Kernel Panic" aesthetic.
*   **Role:** Visualizes the metrics from the Rust backend for human operators/judges.
*   **Components:**
    *   **Tab-based Navigation:** Overview, Charts, Agents, Integration sections.
    *   **Live Metrics:** Real-time block gap, registry size, gap velocity with color-coded status indicators.
    *   **AI Prediction Display:** Shows predicted gap, congestion probability, and recommendations.
    *   **Agent Management:** Register agents, view queue status, submit transactions.
    *   **MetaMask Integration:** Wallet connection/disconnection for transaction signing.
    *   **Live Charts:** Registry size over time visualization.
    *   **Chaos Switch:** "Inject Latency" button for demos.
    *   **Integration Guide:** Copy-paste code snippets for Python/JS bots.

---

## 4. 24-Hour Build Plan

### Phase 1: The Rust Core (Hours 0-6)
*   **Objective:** Initialize Rust project and successfully read "Proposed" and "Notarized" events.
*   **Task:** `cargo new pulse-core`.
*   **Task:** Implement `Watcher` struct to poll MX API.
*   **Task:** Parse block headers to find the "Supernova" specific fields (`proposer`, `notarized_headers`).

### Phase 2: The Logic & Server (Hours 6-10)
*   **Objective:** Calculate metrics, add prediction, and serve them.
*   **Task:** Implement the sliding window logic to match Proposed Blocks with their Executed counterparts.
*   **Task:** Implement `calculate_velocity()` to detect trends.
*   **Task:** Spin up `axum` server to serve the `/status` endpoint.

### Phase 3: The Frontend & Demo Utils (Hours 10-18)
*   **Objective:** Build the dashboard and "Chaos Mode".
*   **Task:** `npx create-next-app@latest pulse-web`.
*   **Task:** Style it: Black background, white courier font, blinking cursor effects.
*   **Task:** Implement the "Chaos" toggle in Frontend that calls `POST /simulate` on Backend.
*   **Task:** Create the "Integration Snippets" UI component.

### Phase 4: Polish & Docs (Hours 18-24)
*   **Objective:** Make it demo-ready.
*   **Task:** Add a "Simulation Mode" to the Rust backend to artificially induce lag (so judges can see the RED status without crashing the actual testnet).
*   **Task:** Write `README.md` with "How to run" for both the Rust binary and the web app.

---

## 5. Technical Stack
*   **Backend:** Rust
    *   `tokio` (Async Runtime)
    *   `reqwest` (HTTP Client)
    *   `axum` (Web Server)
    *   `serde` (JSON Parsing)
*   **Frontend:** TypeScript, Next.js
    *   `tailwindcss` (Styling)
    *   `recharts` (or similar for simple line graphs)

## 6. Agent Execution Gateway Features

### Multi-Agent Coordination
*   **Resource Locking:** Tracks which agents are using which resources (tokens, contracts) to prevent conflicts.
*   **Conflict Detection:** Identifies when multiple agents want to use the same resource simultaneously.
*   **Priority System:** Agents can specify priority (1-10) for transaction execution.
*   **Agent Health Monitoring:** Tracks execution counts, success rates, and failure rates for each agent.

### Transaction Execution
*   **Pre-signed Transaction Support:** Agents can submit pre-signed transaction hex for real execution on MultiversX network.
*   **AI-Controlled Execution:** Execution processor respects AI recommendations, automatically pausing during predicted congestion.
*   **Transaction Broadcasting:** Real transaction broadcasting to MultiversX API endpoints.
*   **Simulation Mode:** Falls back to simulation if no signed transaction provided (for demos/testing).

### Frontend Integration
*   **MetaMask Wallet Connection:** Users can connect/disconnect MetaMask wallet for transaction signing.
*   **Agent Dashboard:** Visual interface for agent registration, queue monitoring, and transaction submission.
*   **Real-time Updates:** Live polling of agent status, queue sizes, and health metrics.

## 7. Future Roadmap
*   **Smart Contract Integration:** An on-chain Oracle that posts the block gap metric.
*   **Enhanced AI Models:** More sophisticated prediction models (LSTM, transformer-based).
*   **Multi-network Support:** Expanded support for additional blockchain networks.