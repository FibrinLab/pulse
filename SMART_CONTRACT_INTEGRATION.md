# Smart Contract Integration Plan

## Overview

This document outlines the planned smart contract integration for PULSE, enabling onchain oracle functionality and conditional execution.

## Architecture

### 1. PULSE Oracle Contract

**Purpose:** Store lag metrics onchain for trustless access

**Contract Features:**
- Stores latest `block_gap`, `registry_size`, `gap_velocity`
- Stores AI recommendation (`EXECUTE`/`WAIT`/`PAUSE`)
- Stores timestamp of last update
- Owner-controlled update function (called by PULSE backend)
- Public read functions for agents

**Contract Structure:**
```rust
struct PulseMetrics {
    block_gap: u64,
    registry_size: u64,
    gap_velocity: i64,  // Fixed-point representation
    ai_recommendation: u8,  // 0=EXECUTE, 1=WAIT, 2=PAUSE
    last_update: u64,  // Timestamp
}
```

### 2. Conditional Execution Contract

**Purpose:** Enable agents to set onchain conditions for execution

**Contract Features:**
- Agents register execution conditions
- Conditions checked before transaction execution
- Example: "only execute if block_gap < 5"
- Automatic execution when conditions are met

**Example Condition:**
```rust
struct ExecutionCondition {
    max_block_gap: u64,
    max_congestion_probability: u64,  // Scaled to 10000 (0.5 = 5000)
    required_recommendation: u8,  // 0=EXECUTE, 1=WAIT, 2=PAUSE
}
```

### 3. Integration Points

**Backend Integration:**
1. Deploy Oracle contract on MultiversX Devnet
2. Backend updates Oracle contract after each metrics update
3. Backend reads conditions from Conditional Execution contract
4. Execute transactions only when conditions are met

**Agent Integration:**
1. Agents read metrics from Oracle contract (trustless)
2. Agents set conditions in Conditional Execution contract
3. Agents submit transactions with condition references
4. PULSE checks conditions before execution

## Implementation Status

**Current Status:** Planned / Stub

**Why Not Implemented:**
- Smart contract development requires Rust/WASM compilation
- Contract deployment and testing needs separate setup
- Tier 2 feature (optional for demo)
- Core functionality (Tier 1) is complete and production-ready

**Implementation Estimate:**
- Oracle Contract: 1 day
- Conditional Execution Contract: 0.5 days
- Backend Integration: 0.5 days
- Testing: 0.5 days
- **Total: ~2.5 days**

## Future Work

1. **Phase 1:** Deploy Oracle contract, update from backend
2. **Phase 2:** Implement Conditional Execution contract
3. **Phase 3:** Integrate with backend execution processor
4. **Phase 4:** Agent SDK for onchain condition setting

## Benefits

- **Trustless Access:** Agents don't need to trust PULSE API
- **Onchain Verification:** Conditions verified onchain
- **Decentralized:** Reduces dependency on central API
- **Production Ready:** Shows complete architecture vision
