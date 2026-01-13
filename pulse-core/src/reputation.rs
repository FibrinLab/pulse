use chrono::Utc;

/// Calculate agent reputation score based on performance metrics
/// 
/// Formula:
/// - Success Rate (60%): successful_executions / total_executions
/// - Volume Score (30%): Logarithmic scaling of total_executions (log10(n+1) * 10)
/// - Uptime Score (10%): Time since registration (normalized to 0-10)
/// 
/// Returns: Reputation score from 0.0 to 100.0
pub fn calculate_reputation(
    total_executions: u64,
    successful_executions: u64,
    registered_at: u64,
) -> f64 {
    // Success Rate Component (0-60 points)
    let success_rate = if total_executions > 0 {
        (successful_executions as f64 / total_executions as f64) * 60.0
    } else {
        30.0 // Default score for new agents (middle ground)
    };
    
    // Volume Score Component (0-30 points)
    // Logarithmic scaling: log10(total_executions + 1) * 10, capped at 30
    let volume_score = if total_executions > 0 {
        (f64::log10(total_executions as f64 + 1.0) * 10.0).min(30.0)
    } else {
        0.0
    };
    
    // Uptime Score Component (0-10 points)
    // Normalize uptime: (days_since_registration / 30) * 10, capped at 10
    let current_time = Utc::now().timestamp() as u64;
    let uptime_seconds = current_time.saturating_sub(registered_at);
    let uptime_days = uptime_seconds as f64 / 86400.0; // Convert to days
    let uptime_score = (uptime_days / 30.0 * 10.0).min(10.0);
    
    // Combine components
    let reputation = success_rate + volume_score + uptime_score;
    
    // Ensure score is within bounds
    reputation.max(0.0).min(100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_perfect_reputation() {
        let now = Utc::now().timestamp() as u64;
        let registered_at = now - (35 * 86400); // 35 days ago
        let score = calculate_reputation(1000, 1000, registered_at);
        // Should be close to 100 (60 + 30 + 10)
        assert!(score >= 95.0 && score <= 100.0);
    }
    
    #[test]
    fn test_new_agent() {
        let now = Utc::now().timestamp() as u64;
        let score = calculate_reputation(0, 0, now);
        // New agents get default score (30 + 0 + 0)
        assert!(score >= 25.0 && score <= 35.0);
    }
    
    #[test]
    fn test_low_success_rate() {
        let now = Utc::now().timestamp() as u64;
        let registered_at = now - (60 * 86400);
        let score = calculate_reputation(100, 30, registered_at); // 30% success rate
        // Should be low: (18) + (20) + (10) = ~48
        assert!(score < 60.0);
    }
}
