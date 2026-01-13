# PULSE Smart Contracts

MultiversX smart contracts for onchain oracle functionality and conditional execution.

## Overview

This workspace contains two smart contracts:

1. **PULSE Oracle Contract** (`pulse-oracle`) - Stores network metrics onchain
2. **Conditional Execution Contract** (`pulse-conditional-execution`) - Enables agents to set execution conditions

## Contracts

### 1. PULSE Oracle Contract

Stores real-time network metrics onchain for trustless access by agents.

**Storage:**
- `block_gap`: Current block gap (proposed - executed blocks)
- `registry_size`: Number of unmatched shard blocks
- `gap_velocity`: Rate of change (fixed-point: velocity * 10000)
- `ai_recommendation`: AI recommendation (0=EXECUTE, 1=WAIT, 2=PAUSE)
- `last_update`: Timestamp of last update

**Endpoints:**
- `init()` - Initialize contract (sets deployer as owner)
- `updateMetrics(block_gap, registry_size, gap_velocity, ai_recommendation)` - Update metrics (owner only)
- `getBlockGap()` - Get current block gap
- `getRegistrySize()` - Get current registry size
- `getGapVelocity()` - Get gap velocity (returns fixed-point value)
- `getAiRecommendation()` - Get AI recommendation
- `getLastUpdate()` - Get last update timestamp
- `getMetrics()` - Get all metrics at once (gas-efficient)
- `transferOwnership(new_owner)` - Transfer ownership (owner only)

### 2. Conditional Execution Contract

Allows agents to register execution conditions that must be met before transactions execute.

**Endpoints:**
- `init(oracle_address)` - Initialize contract with Oracle address
- `registerCondition(condition)` - Register a new execution condition
- `updateCondition(condition_id, condition)` - Update existing condition (owner only)
- `removeCondition(condition_id)` - Remove condition (owner only)
- `checkCondition(condition_id)` - Check if condition is met (reads from Oracle)
- `getCondition(condition_id)` - Get condition details
- `getConditionOwner(condition_id)` - Get condition owner
- `getOwnerConditions(owner)` - Get all condition IDs for an owner
- `setOracleAddress(oracle_address)` - Update Oracle address (owner only)
- `transferOwnership(new_owner)` - Transfer ownership (owner only)

**Execution Condition Structure:**
```rust
struct ExecutionCondition {
    max_block_gap: u64,
    max_congestion_probability: u64,  // Scaled to 10000 (0.5 = 5000)
    required_recommendation: u8,  // 0=EXECUTE, 1=WAIT, 2=PAUSE, 255=any
}
```

## Prerequisites

- Rust 1.70+
- MultiversX Contract Build Tools (mxpy or erdpy)
- MultiversX SDK

## Building Contracts

### Using mxpy (Recommended)

```bash
# Install mxpy
pip install multiversx-sdk-cli

# Build Oracle contract
cd pulse-oracle
mxpy contract build

# Build Conditional Execution contract
cd ../pulse-conditional-execution
mxpy contract build
```

### Using Cargo directly

```bash
# Build Oracle contract
cd pulse-oracle
cargo build --target wasm32-unknown-unknown --release

# Build Conditional Execution contract
cd ../pulse-conditional-execution
cargo build --target wasm32-unknown-unknown --release
```

## Deployment

### 1. Deploy Oracle Contract

```bash
cd pulse-oracle
mxpy contract deploy --chain D --project . --pem ~/my-wallet.pem
```

### 2. Deploy Conditional Execution Contract

```bash
cd pulse-conditional-execution
mxpy contract deploy \
  --chain D \
  --project . \
  --pem ~/my-wallet.pem \
  --arguments <ORACLE_CONTRACT_ADDRESS>
```

## Integration with PULSE Backend

### Updating Oracle Metrics

The PULSE backend should call `updateMetrics` after each metrics update cycle:

```rust
// Pseudo-code for backend integration
async fn update_oracle_metrics(
    oracle_contract: &Address,
    metrics: &PulseStatus,
) -> Result<()> {
    // Convert gap_velocity to fixed-point (multiply by 10000)
    let gap_velocity_fixed = (metrics.gap_velocity * 10000.0) as i64;
    
    // Convert AI recommendation to u8
    let ai_rec = match metrics.ai_recommendation.as_str() {
        "EXECUTE" => 0,
        "WAIT" => 1,
        "PAUSE" => 2,
        _ => 0,
    };
    
    // Call contract updateMetrics endpoint
    // (Implementation depends on MultiversX SDK version)
    update_metrics(
        oracle_contract,
        metrics.block_gap,
        metrics.registry_size,
        gap_velocity_fixed,
        ai_rec,
    ).await?;
    
    Ok(())
}
```

### Checking Conditions

Before executing transactions, the backend should check conditions:

```rust
// Pseudo-code
async fn check_execution_condition(
    conditional_contract: &Address,
    condition_id: u64,
) -> Result<bool> {
    // Call checkCondition endpoint
    let is_met = check_condition(conditional_contract, condition_id).await?;
    Ok(is_met)
}
```

## Testing

### Local Testing

```bash
# Run tests (when test files are added)
cargo test
```

### Testnet Testing

1. Deploy contracts to Devnet/Testnet
2. Update Oracle metrics using backend
3. Register conditions and verify they work
4. Test condition checking

## Network Information

- **Devnet API**: https://devnet-api.multiversx.com
- **Testnet API**: https://testnet-api.multiversx.com
- **Mainnet API**: https://api.multiversx.com
- **Block Time**: ~6 seconds
- **Gas Cost**: ~$0.002 per transaction

Reference: [MultiversX Documentation](https://docs.multiversx.com/welcome/welcome-to-multiversx)

## Future Enhancements

1. Add events for metric updates and condition status changes
2. Implement condition expiration (time-based conditions)
3. Add condition templates for common use cases
4. Support for complex condition logic (AND/OR operations)
5. Batch condition checking for gas efficiency
6. Oracle multi-signer support for decentralization
