#![no_std]

multiversx_sc::imports!();

/// PULSE Oracle Contract
/// 
/// Stores real-time network metrics onchain for trustless access by agents.
/// Metrics are updated by the PULSE backend and can be read by any agent.
#[multiversx_sc::contract]
pub trait PulseOracle {
    #[init]
    fn init(&self) {
        self.owner().set(&self.blockchain().get_caller());
    }

    /// Update metrics (only callable by owner/backend)
    #[endpoint(updateMetrics)]
    fn update_metrics(
        &self,
        block_gap: u64,
        registry_size: u64,
        gap_velocity: i64,  // Fixed-point: velocity * 10000 (e.g., 0.5 blk/s = 5000)
        ai_recommendation: u8,  // 0=EXECUTE, 1=WAIT, 2=PAUSE
    ) {
        self.require_owner();
        
        let current_timestamp = self.blockchain().get_block_timestamp();
        
        self.block_gap().set(block_gap);
        self.registry_size().set(registry_size);
        self.gap_velocity().set(gap_velocity);
        self.ai_recommendation().set(ai_recommendation);
        self.last_update().set(current_timestamp);
    }

    /// Get current block gap
    #[view(getBlockGap)]
    fn get_block_gap(&self) -> u64 {
        self.block_gap().get()
    }

    /// Get current registry size
    #[view(getRegistrySize)]
    fn get_registry_size(&self) -> u64 {
        self.registry_size().get()
    }

    /// Get current gap velocity (returns fixed-point: divide by 10000 to get blocks/second)
    #[view(getGapVelocity)]
    fn get_gap_velocity(&self) -> i64 {
        self.gap_velocity().get()
    }

    /// Get current AI recommendation (0=EXECUTE, 1=WAIT, 2=PAUSE)
    #[view(getAiRecommendation)]
    fn get_ai_recommendation(&self) -> u8 {
        self.ai_recommendation().get()
    }

    /// Get timestamp of last update
    #[view(getLastUpdate)]
    fn get_last_update(&self) -> u64 {
        self.last_update().get()
    }

    /// Get all metrics at once (gas-efficient)
    #[view(getMetrics)]
    fn get_metrics(&self) -> MultiValue5<u64, u64, i64, u8, u64> {
        (
            self.block_gap().get(),
            self.registry_size().get(),
            self.gap_velocity().get(),
            self.ai_recommendation().get(),
            self.last_update().get(),
        ).into()
    }

    /// Transfer ownership (only callable by current owner)
    #[endpoint(transferOwnership)]
    fn transfer_ownership(&self, new_owner: ManagedAddress) {
        self.require_owner();
        self.owner().set(&new_owner);
    }

    // --- Storage ---

    #[storage_mapper("owner")]
    fn owner(&self) -> SingleValueMapper<ManagedAddress>;

    #[storage_mapper("blockGap")]
    fn block_gap(&self) -> SingleValueMapper<u64>;

    #[storage_mapper("registrySize")]
    fn registry_size(&self) -> SingleValueMapper<u64>;

    #[storage_mapper("gapVelocity")]
    fn gap_velocity(&self) -> SingleValueMapper<i64>;

    #[storage_mapper("aiRecommendation")]
    fn ai_recommendation(&self) -> SingleValueMapper<u8>;

    #[storage_mapper("lastUpdate")]
    fn last_update(&self) -> SingleValueMapper<u64>;

    // --- Internal Functions ---

    fn require_owner(&self) {
        let caller = self.blockchain().get_caller();
        let owner = self.owner().get();
        require!(caller == owner, "Only owner can call this function");
    }
}
