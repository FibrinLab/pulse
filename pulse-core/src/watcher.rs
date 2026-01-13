use chrono::Utc;
use reqwest::Client;
use std::sync::Arc;
use crate::types::AppState;
use crate::api::{fetch_latest_blocks, fetch_metachain_details};
use crate::metrics::update_metrics;

pub async fn run_watcher(state: Arc<AppState>) {
    let client = Client::new();
    let mut interval = tokio::time::interval(std::time::Duration::from_millis(1000));
    
    println!("[WATCHER] Started polling loop (1s interval)");

    loop {
        interval.tick().await;

        // Get current network
        let network = state.network.read().unwrap().clone();
        
        // 1. Fetch Latest Blocks
        match fetch_latest_blocks(&client, &network).await {
            Ok(blocks) => {
                if let Some(_latest) = blocks.first() {
                    process_blocks(&client, &state, blocks, &network).await;
                }
            }
            Err(e) => eprintln!("[ERROR] Failed to fetch blocks from {}: {}", network, e),
        }
    }
}

async fn process_blocks(client: &Client, state: &Arc<AppState>, blocks: Vec<crate::types::BlockSummary>, network: &str) {
    let mut metachain_blocks_to_fetch = Vec::new();
    let mut max_proposed_nonce = 0u64;

    // Scope for locking registry to update proposals
    let registry_size_before: usize;
    {
        let mut registry = state.proposal_registry.write().unwrap();
        registry_size_before = registry.len();
        let mut status = state.status.write().unwrap();
        
        for block in &blocks {
            if block.shard != 4294967295 {
                // Store timestamp if not exists
                registry.entry(block.hash.clone()).or_insert(block.timestamp);
                
                if block.nonce > status.last_proposed_block {
                    status.last_proposed_block = block.nonce;
                    max_proposed_nonce = block.nonce;
                }
            } else {
                metachain_blocks_to_fetch.push(block.hash.clone());
            }
        }
        let registry_size_after = registry.len();
        if registry_size_after > registry_size_before {
            println!("[DIAG] Added {} new shard blocks to registry (total: {})", 
                registry_size_after - registry_size_before, registry_size_after);
        }
    } // Unlock registry

    // Fetch details without holding lock
    for hash in metachain_blocks_to_fetch {
        // Check if we've already processed this metachain block
        let already_processed = {
            let processed_blocks = state.processed_metachain_blocks.read().unwrap();
            processed_blocks.contains_key(&hash)
        };
        if already_processed {
            continue; // Skip already processed blocks
        }
        
        if let Ok(details) = fetch_metachain_details(client, &hash, network).await {
            // Find the block nonce for this metachain block to update status
            let mut metachain_nonce = 0;
            if let Some(b) = blocks.iter().find(|b| b.hash == hash) {
                metachain_nonce = b.nonce;
            }

            let notarization_time = details.timestamp;
            let current_time = Utc::now().timestamp();
            
            // Process registry in a scoped block to ensure lock is released before await
            let (registry_size_after_match, matched_lags, diagnostic_info) = {
                let mut registry = state.proposal_registry.write().unwrap();
                let _matched_count = details.notarizedBlocksHashes.len();
                let mut matched_lags = Vec::new();
                let mut diagnostic_info = Vec::new();
                
                println!("[DIAG] Metachain block #{}: notarization_time={}, current_time={}, age={}s, notarized_blocks_count={}", 
                    metachain_nonce, notarization_time, current_time, current_time - notarization_time, details.notarizedBlocksHashes.len());
                
                for shard_hash in details.notarizedBlocksHashes {
                    if let Some(&proposal_time) = registry.get(&shard_hash) {
                        let lag_seconds = notarization_time - proposal_time;
                        let lag_ms = lag_seconds * 1000;
                        matched_lags.push(lag_ms);
                        diagnostic_info.push((proposal_time, notarization_time, lag_seconds, lag_ms));
                        
                        // Clean up registry
                        registry.remove(&shard_hash);
                    }
                }
                let registry_size_after_match = registry.len();
                (registry_size_after_match, matched_lags, diagnostic_info)
            }; // Lock released here
            
            // Diagnostic logging
            if !matched_lags.is_empty() {
                println!("[DIAG] Found {} matched shard blocks:", matched_lags.len());
                for (idx, (prop_time, notar_time, lag_sec, lag_ms_val)) in diagnostic_info.iter().enumerate() {
                    println!("[DIAG]   Match {}: proposal={}, notarization={}, lag={}s ({}ms)", 
                        idx + 1, prop_time, notar_time, lag_sec, lag_ms_val);
                }
                let avg_lag_sec = matched_lags.iter().sum::<i64>() as f64 / matched_lags.len() as f64 / 1000.0;
                let min_lag = matched_lags.iter().min().unwrap_or(&0);
                let max_lag = matched_lags.iter().max().unwrap_or(&0);
                println!("[DIAG] Lag stats: min={}ms, max={}ms, avg={:.1}ms ({:.2}s)", 
                    min_lag, max_lag, avg_lag_sec * 1000.0, avg_lag_sec);
            } else {
                println!("[DIAG] WARNING: No matched shard blocks found! Registry size={}", registry_size_after_match);
            }
            
            // Mark this block as processed
            {
                let mut processed = state.processed_metachain_blocks.write().unwrap();
                processed.insert(hash.clone(), metachain_nonce);
                
                // Cleanup old processed blocks (keep last 1000)
                if processed.len() > 1000 {
                    let mut entries: Vec<(String, u64)> = processed.iter().map(|(k, v)| (k.clone(), *v)).collect();
                    entries.sort_by_key(|(_, nonce)| *nonce);
                    let to_remove = entries.len() - 1000;
                    for (hash_to_remove, _) in entries.iter().take(to_remove) {
                        processed.remove(hash_to_remove);
                    }
                }
            }
            
            // Update metrics based on block gap and registry size (not notarization delay)
            let (block_gap, registry_size_for_metrics) = {
                let status = state.status.read().unwrap();
                let gap = status.last_proposed_block.saturating_sub(metachain_nonce);
                let size = registry_size_after_match as u64;
                (gap, size)
            };
            
            update_metrics(state, block_gap, registry_size_for_metrics, metachain_nonce, network).await;
            
            {
                let status = state.status.read().unwrap();
                println!("[{}] Block #{}: Gap={} blocks, Registry={} unmatched, Status={}, Velocity={:.2} blk/s", 
                    network.to_uppercase(),
                    metachain_nonce,
                    status.block_gap,
                    status.registry_size,
                    status.status,
                    status.gap_velocity
                );
            }
            
        } else {
            eprintln!("[{}] Failed to fetch metachain block details: {}", network.to_uppercase(), hash);
        }
    }
    
    // Cleanup old registry entries (older than 5 mins) - run after processing all metachain blocks
    {
        let mut registry = state.proposal_registry.write().unwrap();
        let now = Utc::now().timestamp();
        let before_cleanup = registry.len();
        registry.retain(|_, &mut ts| now - ts < 300);
        let after_cleanup = registry.len();
        if before_cleanup != after_cleanup {
            println!("[{}] Cleaned up {} stale registry entries (before: {}, after: {})", 
                network.to_uppercase(), before_cleanup - after_cleanup, before_cleanup, after_cleanup);
        }
    }
    
    if max_proposed_nonce > 0 {
        let status = state.status.read().unwrap();
        if max_proposed_nonce != status.last_proposed_block {
            // This is handled above, but we can add logging here if needed
        }
        drop(status);
    }
}
