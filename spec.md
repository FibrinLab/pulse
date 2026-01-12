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
1.  **Lag Monitor:** Real-time calculation of the time difference between Block Proposal and Execution Notarization.
2.  **Traffic Light API:** Agents query Pulse before acting.
    *   `GREEN`: Execution is keeping up with Consensus. Safe to trade.
    *   `RED`: Backpressure detected (Lag > Threshold). Pause operations to avoid failed txs/slippage.
3.  **Predictive Velocity:** Calculates the *rate of change* of the lag. If congestion is accelerating, Pulse warns agents *before* the critical threshold is breached.
4.  **"Chaos Mode" (Demo Feature):** A simulation toggle that artificially injects network lag, allowing judges to verify the "Circuit Breaker" functionality instantly, even if the real network is stable.
5.  **Hacker Dashboard:** A minimalist, typewriter-styled web dashboard (Next.js) visualizing the network state.

---

## 3. Architecture

### A. The Watcher (Rust Backend)
*   **Tech:** Rust (`tokio`, `reqwest`, `axum`).
*   **Role:** High-performance background process.
*   **Logic:**
    *   Polls the MultiversX Devnet/Shadow Fork API.
    *   Tracks `Latest Proposed Block` vs `Latest Notarized Block`.
    *   **Metric:** Calculates `Lag_ms` and `Lag_Velocity` (derivative).
    *   **Simulation:** Listens for "Chaos" triggers to override real data.
    *   Exposes a fast JSON API at `http://localhost:8080`.

**Endpoint:** `GET /status`
**Response:**
```json
{
  "status": "GO",           // "GO" or "STOP"
  "lag_ms": 88,             // Milliseconds of execution lag
  "velocity": "+12ms/s",    // Is lag increasing or decreasing?
  "network_pulse": "STABLE", // "STABLE", "WARNING", "CONGESTED"
  "proposed_block": 10050,
  "executed_block": 10049
}
```

### B. The Visualizer (Next.js Frontend)
*   **Tech:** Next.js 14 (App Router), Tailwind CSS.
*   **Design:** Black & White, Monospace/Typewriter font, "Kernel Panic" aesthetic.
*   **Role:** Visualizes the metrics from the Rust backend for human operators/judges.
*   **Components:**
    *   **Live Graph:** Lag over time.
    *   **Chaos Switch:** "Inject Latency" button for demos.
    *   **Dev Corner:** Copy-paste code snippets for Python/JS bots.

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

## 6. Future Roadmap
*   **Smart Contract Integration:** An on-chain Oracle that posts the "Lag" metric.
*   **Predictive AI:** Use historical lag data to predict upcoming congestion.