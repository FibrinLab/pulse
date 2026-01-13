#![allow(non_snake_case)]

pub mod config;
mod pulse_conditional_execution_proxy;

use config::Config;
use multiversx_sc_snippets::imports::*;
use pulse_conditional_execution_proxy::ExecutionCondition;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::Path,
};

const STATE_FILE: &str = "state.toml";

pub async fn pulse_conditional_execution_cli() {
    env_logger::init();

    let mut args = std::env::args();
    let _ = args.next();
    let cmd = args.next().expect("at least one argument required");
    let config = Config::new();
    let mut interact = ContractInteract::new(config).await;
    match cmd.as_str() {
        "deploy" => interact.deploy().await,
        "registerCondition" => interact.register_condition().await,
        "updateCondition" => interact.update_condition().await,
        "removeCondition" => interact.remove_condition().await,
        "checkCondition" => interact.check_condition().await,
        "getCondition" => interact.get_condition().await,
        "getConditionOwner" => interact.get_condition_owner().await,
        "getOwnerConditions" => interact.get_owner_conditions().await,
        "setOracleAddress" => interact.set_oracle_address().await,
        "transferOwnership" => interact.transfer_ownership().await,
        _ => panic!("unknown command: {}", &cmd),
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    contract_address: Option<Bech32Address>
}

impl State {
        // Deserializes state from file
        pub fn load_state() -> Self {
            if Path::new(STATE_FILE).exists() {
                let mut file = std::fs::File::open(STATE_FILE).unwrap();
                let mut content = String::new();
                file.read_to_string(&mut content).unwrap();
                toml::from_str(&content).unwrap()
            } else {
                Self::default()
            }
        }
    
        /// Sets the contract address
        pub fn set_address(&mut self, address: Bech32Address) {
            self.contract_address = Some(address);
        }
    
        /// Returns the contract address
        pub fn current_address(&self) -> &Bech32Address {
            self.contract_address
                .as_ref()
                .expect("no known contract, deploy first")
        }
    }
    
    impl Drop for State {
        // Serializes state to file
        fn drop(&mut self) {
            let mut file = std::fs::File::create(STATE_FILE).unwrap();
            file.write_all(toml::to_string(self).unwrap().as_bytes())
                .unwrap();
        }
    }

pub struct ContractInteract {
    interactor: Interactor,
    wallet_address: Address,
    contract_code: BytesValue,
    state: State
}

impl ContractInteract {
    pub async fn new(config: Config) -> Self {
        let mut interactor = Interactor::new(config.gateway_uri())
            .await
            .use_chain_simulator(config.use_chain_simulator());

        interactor.set_current_dir_from_workspace("pulse-conditional-execution");
        let wallet_address = interactor.register_wallet(test_wallets::alice()).await;

        // Useful in the chain simulator setting
        // generate blocks until ESDTSystemSCAddress is enabled
        interactor.generate_blocks_until_all_activations().await;
        
        let contract_code = BytesValue::interpret_from(
            "mxsc:../output/pulse-conditional-execution.mxsc.json",
            &InterpreterContext::default(),
        );

        ContractInteract {
            interactor,
            wallet_address,
            contract_code,
            state: State::load_state()
        }
    }

    pub async fn deploy(&mut self) {
        let oracle_address = ManagedAddress::<StaticApi>::zero();

        let new_address = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .gas(30_000_000u64)
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .init(oracle_address)
            .code(&self.contract_code)
            .returns(ReturnsNewAddress)
            .run()
            .await;
        let new_address_bech32 = new_address.to_bech32_default();
        println!("new address: {new_address_bech32}");
        self.state.set_address(new_address_bech32);
    }

    pub async fn register_condition(&mut self) {
        let condition = ExecutionCondition {
            max_block_gap: 10u64,
            max_congestion_probability: 50u64,
            required_recommendation: 1u8,
        };

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .register_condition(condition)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn update_condition(&mut self) {
        let condition_id = 0u64;
        let condition = ExecutionCondition {
            max_block_gap: 10u64,
            max_congestion_probability: 50u64,
            required_recommendation: 1u8,
        };

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .update_condition(condition_id, condition)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn remove_condition(&mut self) {
        let condition_id = 0u64;

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .remove_condition(condition_id)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn check_condition(&mut self) {
        let condition_id = 0u64;

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .check_condition(condition_id)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn get_condition(&mut self) {
        let condition_id = 0u64;

        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .get_condition(condition_id)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
    }

    pub async fn get_condition_owner(&mut self) {
        let condition_id = 0u64;

        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .get_condition_owner(condition_id)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
    }

    pub async fn get_owner_conditions(&mut self) {
        let owner = ManagedAddress::<StaticApi>::zero();

        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .get_owner_conditions(owner)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
    }

    pub async fn set_oracle_address(&mut self) {
        let oracle_address = ManagedAddress::<StaticApi>::zero();

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .set_oracle_address(oracle_address)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn transfer_ownership(&mut self) {
        let new_owner = ManagedAddress::<StaticApi>::zero();

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(pulse_conditional_execution_proxy::PulseConditionalExecutionProxy)
            .transfer_ownership(new_owner)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

}
