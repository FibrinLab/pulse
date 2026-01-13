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
- `getMetrics()` - Get all metrics at once (gas-efficient, returns block_gap, registry_size, gap_velocity, ai_recommendation)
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

- Rust `≥ 1.85.0` (install via rustup)
- `wasm32-unknown-unknown` target: `rustup target add wasm32-unknown-unknown`
- Node.js `≥ 20` (optional, for frontend integration)

**Note:** `multiversx-sc-meta` v0.64.0 has a known compilation bug (`CARGO_HOME` compile error), so we use Cargo directly instead.

## Building Contracts

**⚠️ Important:** MultiversX smart contracts require `sc-meta` to properly set up the build environment (allocator, panic handler, etc.). Building directly with `cargo build` will fail with allocator/panic handler errors.

**Current Status:** 
- ✅ `sc-meta` v0.63.0 is installed and working
- ✅ Dependencies are correctly configured (0.63.0)
- ✅ Contracts have been restructured with `meta/` and `wasm/` subdirectories
- ✅ Contract structure matches MultiversX template format
- ✅ `pulse-oracle` builds successfully with `sc-meta all build`
- ✅ `pulse-conditional-execution` builds successfully (warnings only: deprecated `execute_on_dest_context`; can switch to `.sync_call()` later)

### Installing sc-meta (Required)

MultiversX contracts must be built using `sc-meta`. Install version 0.63.0 (which works):

```bash
# Install sc-meta v0.63.0 (recommended - avoids the v0.64.0 bug)
PATH="$HOME/.cargo/bin:$PATH" cargo install multiversx-sc-meta --version 0.63.0 --locked

# Or install the latest version (may have bugs):
# PATH="$HOME/.cargo/bin:$PATH" cargo install multiversx-sc-meta
```

**Note:** Version 0.63.0 works correctly. Version 0.64.0 has a compilation bug and should be avoided until fixed.

### Building Contracts

Each contract is now structured as a standalone MultiversX project with `meta/` and `wasm/` subdirectories:

**Prerequisites:**
- Install Rust 1.90 toolchain: `rustup toolchain install 1.90`
- Install wasm32v1-none target: `rustup target add wasm32v1-none --toolchain 1.90`

**Build Commands:**

```bash
# Build Oracle contract
cd pulse-oracle
sc-meta all build

# Build Conditional Execution contract (has compilation errors - needs TypeAbi fixes)
cd ../pulse-conditional-execution
sc-meta all build
```

The build process will create optimized WASM files in the `output/` directory of each contract:
- `pulse-oracle.wasm` - Compiled contract (2.4K)
- `pulse-oracle.abi.json` - Contract ABI
- `pulse-oracle.mxsc.json` - Packed contract for deployment
- `pulse-oracle.imports.json` - Import definitions

### Project Structure

Each contract follows the MultiversX template structure:

```
pulse-oracle/
├── Cargo.toml          # Contract library
├── src/
│   └── lib.rs          # Contract implementation
├── meta/               # Meta crate for sc-meta
│   ├── Cargo.toml
│   └── src/
│       └── main.rs     # Calls multiversx_sc_meta_lib::cli_main
├── wasm/               # WASM crate for compilation
│   ├── Cargo.toml
│   └── src/
│       └── lib.rs      # WASM adapter endpoints
├── multiversx.json     # Language specification
├── sc-config.toml      # Proxy configuration
└── output/             # Build artifacts (created after build)
    ├── pulse-oracle.wasm
    ├── pulse-oracle.abi.json
    ├── pulse-oracle.mxsc.json
    └── pulse-oracle.imports.json
```

### Using sc-meta (Alternative - Currently has installation issues)

## Deployment

### Creating a Wallet

Before deploying, you'll need a wallet. Create a PEM wallet file for testing:

```bash
# Create wallet directory (if needed)
mkdir -p wallet

# Generate a new PEM wallet
sc-meta wallet new --format pem --outfile ./wallet/wallet-owner.pem
```

**Important:** PEM wallets are for testing only. For production, use secure wallets.

To fund your wallet on Devnet:
1. Go to [Devnet Wallet](https://devnet-wallet.multiversx.com)
2. Log in using your PEM file
3. Use the **Faucet** tool to claim **5 xEGLD** (can be recalled every 24 hours if balance < 1 EGLD)

### Deployment via Interactors

Deployment is done via interactor crates. You'll need to:

1. Create an interactor crate (or use an existing one from a template)
2. Configure the interactor to use your wallet
3. Run the deployment command

Example structure (based on MultiversX templates):

```
pulse-contracts/
├── pulse-oracle/
│   ├── interactor/
│   │   └── src/
│   │       └── main.rs  # Deployment script
│   └── ...
```

**Deploy Oracle Contract:**

```bash
cd pulse-oracle/interactor
cargo run deploy
```

**Current Oracle Deploy (devnet):**
- Address: `erd1qqqqqqqqqqqqqpgqftmh80awu5y7prml5uy7qexykp3k8n9wd8ssj7hsk6`

**Deploy Conditional Execution Contract:**

```bash
cd pulse-conditional-execution/interactor
cargo run deploy --arguments <ORACLE_CONTRACT_ADDRESS>
```

**Current Conditional Execution Deploy (devnet):**
- Address: `erd1qqqqqqqqqqqqqpgq6p9drr32enejy9s4hqxdxqt3quafxcaxd8ssrhpnnl`

For detailed deployment instructions, see the [MultiversX dApp Tutorial](https://docs.multiversx.com/developers/tutorials/your-first-dapp).

**Note:** The contracts use standard MultiversX smart contract structure. You may need to set up interactor crates following the MultiversX template pattern for deployment.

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

**References:**
- [MultiversX Documentation](https://docs.multiversx.com/welcome/welcome-to-multiversx)
- [Build a dApp in 15 minutes](https://docs.multiversx.com/developers/tutorials/your-first-dapp) - Tutorial using sc-meta

## Future Enhancements

1. Add events for metric updates and condition status changes
2. Implement condition expiration (time-based conditions)
3. Add condition templates for common use cases
4. Support for complex condition logic (AND/OR operations)
5. Batch condition checking for gas efficiency
6. Oracle multi-signer support for decentralization
