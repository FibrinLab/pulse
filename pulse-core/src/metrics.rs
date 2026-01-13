use chrono::Utc;
use std::{
    collections::{VecDeque, hash_map::DefaultHasher},
    sync::Arc,
    hash::{Hash, Hasher},
};
use crate::types::{AppState, DecisionLogEntry};
use crate::ai::predict_congestion;
use crate::llm::generate_explanation;

pub async fn update_metrics(
    state: &Arc<AppState>,
    block_gap: u64,
    registry_size: u64,
    executed_nonce: u64,
    network: &str,
) {
    let chaos = *state.chaos_mode.read().unwrap();
    
    // Chaos Mode: Artificially increase block gap to simulate congestion
    let final_block_gap = if chaos {
        let mut hasher = DefaultHasher::new();
        Utc::now().timestamp_millis().hash(&mut hasher);
        // Chaos mode: add 5-15 blocks to the gap
        let additional_blocks = (hasher.finish() % 10) + 5;
        block_gap + additional_blocks
    } else {
        block_gap
    };

    let (now, velocity, history_clone) = {
        let mut history = state.block_gap_history.write().unwrap();
        let now = Utc::now().timestamp_millis();
        history.push_back((now, final_block_gap));
        
        // Keep last 30 seconds of history
        while let Some((ts, _)) = history.front() {
            if now - ts > 30000 {
                history.pop_front();
            } else {
                break;
            }
        }

        // Calculate Velocity (Rate of change of block gap: blocks/second)
        let velocity = if history.len() > 2 {
            let (t1, g1) = history.front().unwrap();
            let (t2, g2) = history.back().unwrap();
            let dt_sec = (t2 - t1) as f64 / 1000.0;
            if dt_sec > 0.1 {
                (*g2 as f64 - *g1 as f64) / dt_sec
            } else {
                0.0
            }
        } else {
            0.0
        };

        // Clone history for prediction (lock will be released when this block ends)
        let history_clone: VecDeque<(i64, u64)> = history.iter().cloned().collect();
        (now, velocity, history_clone)
    }; // Lock released here

    // AI Prediction: Simple linear regression on block gap history
    let (predicted_gap, congestion_prob, ai_recommendation) = predict_congestion(&history_clone, final_block_gap, velocity, registry_size);

    // Determine Status based on block gap and gap velocity (registry_size is for visualization only)
    // Thresholds: Gap > 10 blocks OR gap velocity > 1.0 blocks/sec = CONGESTED
    let (status_str, pulse_str) = if final_block_gap > 10 || velocity > 1.0 {
        ("STOP", "CONGESTED")
    } else if final_block_gap > 5 || velocity > 0.5 {
        ("WARNING", "WARNING")
    } else {
        ("GO", "STABLE")
    };

    // Generate LLM explanation (async, but we'll use a fallback if it takes too long)
    let explanation = tokio::time::timeout(
        std::time::Duration::from_millis(800), // 800ms timeout
        generate_explanation(
            &ai_recommendation,
            final_block_gap,
            predicted_gap,
            velocity,
            congestion_prob,
            registry_size,
        )
    ).await.unwrap_or_else(|_| {
        // Fallback explanation if LLM times out
        format!(
            "{}: Block gap is {} blocks (predicted: {} blocks in 15s). Gap velocity: {:.2} blk/s. Congestion probability: {:.1}%.",
            ai_recommendation,
            final_block_gap,
            predicted_gap,
            velocity,
            congestion_prob * 100.0
        )
    });
    
    let mut status = state.status.write().unwrap();
    status.block_gap = final_block_gap;
    status.registry_size = registry_size;
    status.gap_velocity = velocity;
    status.status = status_str.to_string();
    status.network_pulse = pulse_str.to_string();
    status.last_executed_block = executed_nonce;
    status.is_chaos_mode = chaos;
    status.network = network.to_string();
    status.predicted_block_gap = predicted_gap;
    status.congestion_probability = congestion_prob;
    status.ai_recommendation = ai_recommendation.clone();
    status.ai_explanation = explanation;
    status.lag_ms = 0; // Legacy field - deprecated
    drop(status);
    
    // Log AI decision
    let mut decision_log = state.ai_decision_log.write().unwrap();
    decision_log.push_back(DecisionLogEntry {
        timestamp: now,
        recommendation: ai_recommendation,
        predicted_block_gap: predicted_gap,
        congestion_probability: congestion_prob,
        block_gap: final_block_gap,
        gap_velocity: velocity,
    });
    
    // Keep last 50 entries
    while decision_log.len() > 50 {
        decision_log.pop_front();
    }
    
    // Optionally update Oracle contract (if wallet is configured)
    // Spawn async task to update Oracle without blocking metrics update
    let state_clone = state.clone();
    let network_clone = network.to_string();
    tokio::spawn(async move {
        if let Err(e) = crate::oracle::update_oracle_metrics(state_clone, &network_clone).await {
            eprintln!("[ORACLE] Failed to update Oracle contract: {}", e);
        }
    });
}
