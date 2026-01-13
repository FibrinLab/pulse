#![no_std]

multiversx_sc::imports!();
use multiversx_sc::derive_imports::*;

/// Execution Condition Structure
#[type_abi]
#[derive(TopEncode, TopDecode, NestedEncode, NestedDecode, Clone, PartialEq, Debug, ManagedVecItem)]
pub struct ExecutionCondition {
    pub max_block_gap: u64,
    pub max_congestion_probability: u64,  // Scaled to 10000 (0.5 = 5000, 1.0 = 10000)
    pub required_recommendation: u8,  // 0=EXECUTE, 1=WAIT, 2=PAUSE (or 255 = any)
}

/// Conditional Execution Contract
/// 
/// Allows agents to register execution conditions that must be met before transactions execute.
/// Conditions are checked against the PULSE Oracle contract metrics.
#[multiversx_sc::contract]
pub trait PulseConditionalExecution {
    #[init]
    fn init(&self, oracle_address: ManagedAddress) {
        self.oracle_address().set(&oracle_address);
        self.owner().set(&self.blockchain().get_caller());
    }

    /// Register an execution condition for an agent
    /// Returns condition_id that can be used to reference this condition
    #[endpoint(registerCondition)]
    fn register_condition(
        &self,
        condition: ExecutionCondition,
    ) -> u64 {
        let caller = self.blockchain().get_caller();
        let condition_id = self.next_condition_id().get();
        
        self.condition_owner(&condition_id).set(&caller);
        self.condition(&condition_id).set(&condition);
        self.next_condition_id().update(|id| *id += 1);
        
        condition_id
    }

    /// Update an existing condition (only by owner)
    #[endpoint(updateCondition)]
    fn update_condition(
        &self,
        condition_id: u64,
        condition: ExecutionCondition,
    ) {
        let caller = self.blockchain().get_caller();
        require!(
            self.condition_owner(&condition_id).get() == caller,
            "Only condition owner can update"
        );
        require!(
            self.condition(&condition_id).is_empty() == false,
            "Condition does not exist"
        );
        
        self.condition(&condition_id).set(&condition);
    }

    /// Remove a condition (only by owner)
    #[endpoint(removeCondition)]
    fn remove_condition(&self, condition_id: u64) {
        let caller = self.blockchain().get_caller();
        require!(
            self.condition_owner(&condition_id).get() == caller,
            "Only condition owner can remove"
        );
        
        self.condition(&condition_id).clear();
        self.condition_owner(&condition_id).clear();
    }

    /// Check if a condition is met (reads from Oracle contract)
    /// Returns true if condition is satisfied
    #[endpoint(checkCondition)]
    fn check_condition(&self, condition_id: u64) -> bool {
        require!(
            self.condition(&condition_id).is_empty() == false,
            "Condition does not exist"
        );

        let condition = self.condition(&condition_id).get();
        
        // Read metrics from Oracle contract
        let oracle_address = self.oracle_address().get();
        let mut oracle_contract = self.contract_proxy(oracle_address);
        
        let (block_gap, _registry_size, _gap_velocity, ai_recommendation, _last_update): (u64, u64, i64, u8, u64) = 
            oracle_contract.get_metrics().execute_on_dest_context();
        
        // Check block gap
        if block_gap > condition.max_block_gap {
            return false;
        }
        
        // Check congestion probability (we approximate from gap_velocity and block_gap)
        // For simplicity, we use block_gap as proxy for congestion
        // In production, Oracle could expose congestion_probability directly
        let congestion_estimate = (block_gap as u64 * 10000) / 10; // Normalize to 10000 scale
        if congestion_estimate > condition.max_congestion_probability {
            return false;
        }
        
        // Check AI recommendation
        if condition.required_recommendation != 255 && 
           ai_recommendation != condition.required_recommendation {
            return false;
        }
        
        true
    }

    /// Get condition details
    #[view(getCondition)]
    fn get_condition(&self, condition_id: u64) -> Option<ExecutionCondition> {
        if self.condition(&condition_id).is_empty() {
            return None;
        }
        Some(self.condition(&condition_id).get())
    }

    /// Get condition owner
    #[view(getConditionOwner)]
    fn get_condition_owner(&self, condition_id: u64) -> Option<ManagedAddress> {
        if self.condition_owner(&condition_id).is_empty() {
            return None;
        }
        Some(self.condition_owner(&condition_id).get())
    }

    /// Get all condition IDs for an owner
    #[view(getOwnerConditions)]
    fn get_owner_conditions(&self, owner: ManagedAddress) -> ManagedVec<u64> {
        // Note: This requires iterating through all conditions (gas-expensive)
        // In production, consider using a mapper that stores owner -> condition_ids
        let mut result = ManagedVec::new();
        let next_id = self.next_condition_id().get();
        
        for id in 0..next_id {
            if !self.condition_owner(&id).is_empty() && 
               self.condition_owner(&id).get() == owner {
                result.push(id);
            }
        }
        
        result
    }

    /// Update Oracle contract address (only owner)
    #[endpoint(setOracleAddress)]
    fn set_oracle_address(&self, oracle_address: ManagedAddress) {
        self.require_owner();
        self.oracle_address().set(&oracle_address);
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

    #[storage_mapper("oracleAddress")]
    fn oracle_address(&self) -> SingleValueMapper<ManagedAddress>;

    #[storage_mapper("nextConditionId")]
    fn next_condition_id(&self) -> SingleValueMapper<u64>;

    #[storage_mapper("condition")]
    fn condition(&self, condition_id: &u64) -> SingleValueMapper<ExecutionCondition>;

    #[storage_mapper("conditionOwner")]
    fn condition_owner(&self, condition_id: &u64) -> SingleValueMapper<ManagedAddress>;

    // --- Internal Functions ---

    fn require_owner(&self) {
        let caller = self.blockchain().get_caller();
        let owner = self.owner().get();
        require!(caller == owner, "Only owner can call this function");
    }

    // --- Proxy Trait ---

    #[proxy]
    fn contract_proxy(&self, address: ManagedAddress) -> oracle::Proxy<Self::Api>;
}

mod oracle {
    multiversx_sc::imports!();

    #[multiversx_sc::proxy]
    pub trait Oracle {
        #[endpoint(getMetrics)]
        fn get_metrics(&self) -> MultiValue5<u64, u64, i64, u8, u64>;
    }
}
