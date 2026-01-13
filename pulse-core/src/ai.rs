use std::collections::VecDeque;

/// Enhanced ML-based congestion prediction with multiple techniques
/// Returns: (predicted_block_gap, congestion_probability, ai_recommendation)
pub fn predict_congestion(
    history: &VecDeque<(i64, u64)>,
    current_gap: u64,
    velocity: f64,
    _registry_size: u64,
) -> (u64, f64, String) {
    if history.len() < 3 {
        // Not enough data for prediction
        return (current_gap, 0.0, "EXECUTE".to_string());
    }

    // === Feature Engineering ===
    
    // 1. Exponential Moving Average (EMA) - gives more weight to recent data
    let ema_gap = calculate_ema(history, 0.3); // Alpha = 0.3 for smooth but responsive
    
    // 2. Trend Analysis - detect if gap is increasing/decreasing
    let trend = calculate_trend(history);
    
    // 3. Volatility - measure how much the gap is fluctuating
    let volatility = calculate_volatility(history);
    
    // 4. Acceleration - rate of change of velocity (second derivative)
    let acceleration = calculate_acceleration(history);
    
    // === Multiple Prediction Models ===
    
    // Model 1: EMA-based prediction (15 seconds ahead)
    let prediction_horizon_sec = 15.0;
    let ema_prediction = (ema_gap as f64 + velocity * prediction_horizon_sec).max(0.0) as u64;
    
    // Model 2: Linear regression with trend
    let linear_prediction = linear_regression_prediction(history, prediction_horizon_sec);
    
    // Model 3: Velocity-weighted prediction (accounts for momentum)
    let momentum_prediction = (current_gap as f64 + (velocity + acceleration * prediction_horizon_sec) * prediction_horizon_sec).max(0.0) as u64;
    
    // Ensemble: Weighted average of all models
    // EMA gets 40% weight (reliable baseline), Linear gets 30% (trend-aware), Momentum gets 30% (responsive)
    let predicted_gap = (
        ema_prediction as f64 * 0.4 +
        linear_prediction as f64 * 0.3 +
        momentum_prediction as f64 * 0.3
    ) as u64;
    
    // === Enhanced Congestion Probability ===
    
    // Base probability from predicted gap
    let gap_factor = (predicted_gap as f64 / 10.0).min(1.0); // Normalize to 10 blocks threshold
    
    // Velocity factor (growing gap is concerning)
    let velocity_factor = (velocity / 1.0).max(0.0).min(1.0);
    
    // Trend factor (upward trend increases probability)
    let trend_factor = if trend > 0.1 {
        (trend / 2.0).min(1.0) // Strong upward trend
    } else {
        0.0
    };
    
    // Volatility factor (high volatility suggests instability)
    let volatility_factor = (volatility / 5.0).min(1.0);
    
    // Acceleration factor (positive acceleration = gap growing faster)
    let acceleration_factor = if acceleration > 0.0 {
        (acceleration / 0.5).min(1.0)
    } else {
        0.0
    };
    
    // Weighted combination: Gap (40%), Velocity (25%), Trend (15%), Volatility (10%), Acceleration (10%)
    let congestion_prob = (
        gap_factor * 0.40 +
        velocity_factor * 0.25 +
        trend_factor * 0.15 +
        volatility_factor * 0.10 +
        acceleration_factor * 0.10
    ).min(1.0);
    
    // === Smart Recommendation Logic ===
    
    // Multi-factor decision making
    let ai_recommendation = if predicted_gap > 12 || congestion_prob > 0.75 || (velocity > 1.2 && acceleration > 0.1) {
        // High risk: Multiple danger signals
        "PAUSE".to_string()
    } else if predicted_gap > 8 || congestion_prob > 0.60 || (velocity > 0.8 && trend > 0.2) {
        // Medium-high risk: Caution needed
        "WAIT".to_string()
    } else if predicted_gap > 5 || congestion_prob > 0.45 || velocity > 0.5 {
        // Medium risk: Proceed with caution
        "WAIT".to_string()
    } else if predicted_gap <= 2 && congestion_prob < 0.25 && velocity < 0.2 {
        // Low risk: Clear to execute
        "EXECUTE".to_string()
    } else {
        // Moderate conditions: Default to WAIT for safety
        "WAIT".to_string()
    };
    
    (predicted_gap, congestion_prob, ai_recommendation)
}

/// Calculate Exponential Moving Average (EMA) of block gap
/// EMA gives more weight to recent observations
fn calculate_ema(history: &VecDeque<(i64, u64)>, alpha: f64) -> u64 {
    if history.is_empty() {
        return 0;
    }
    
    let values: Vec<u64> = history.iter().map(|(_, gap)| *gap).collect();
    let mut ema = values[0] as f64;
    
    for &value in values.iter().skip(1) {
        ema = alpha * (value as f64) + (1.0 - alpha) * ema;
    }
    
    ema as u64
}

/// Calculate trend (slope) of the gap over time
/// Positive = increasing gap (bad), Negative = decreasing gap (good)
fn calculate_trend(history: &VecDeque<(i64, u64)>) -> f64 {
    if history.len() < 2 {
        return 0.0;
    }
    
    let values: Vec<(f64, f64)> = history.iter()
        .map(|(ts, gap)| (*ts as f64 / 1000.0, *gap as f64))
        .collect();
    
    // Simple linear regression to find slope
    let n = values.len() as f64;
    let sum_x: f64 = values.iter().map(|(x, _)| x).sum();
    let sum_y: f64 = values.iter().map(|(_, y)| y).sum();
    let sum_xy: f64 = values.iter().map(|(x, y)| x * y).sum();
    let sum_x2: f64 = values.iter().map(|(x, _)| x * x).sum();
    
    let denominator = n * sum_x2 - sum_x * sum_x;
    if denominator.abs() < 1e-10 {
        return 0.0;
    }
    
    let slope = (n * sum_xy - sum_x * sum_y) / denominator;
    slope
}

/// Calculate volatility (standard deviation) of block gap
fn calculate_volatility(history: &VecDeque<(i64, u64)>) -> f64 {
    if history.len() < 2 {
        return 0.0;
    }
    
    let values: Vec<f64> = history.iter().map(|(_, gap)| *gap as f64).collect();
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    
    let variance = values.iter()
        .map(|v| (v - mean).powi(2))
        .sum::<f64>() / values.len() as f64;
    
    variance.sqrt()
}

/// Calculate acceleration (rate of change of velocity)
fn calculate_acceleration(history: &VecDeque<(i64, u64)>) -> f64 {
    if history.len() < 4 {
        return 0.0;
    }
    
    // Calculate velocities at different time points
    let mut velocities = Vec::new();
    let values: Vec<(i64, u64)> = history.iter().cloned().collect();
    
    for i in 1..values.len() {
        let dt = (values[i].0 - values[i-1].0) as f64 / 1000.0;
        if dt > 0.1 {
            let dv = values[i].1 as f64 - values[i-1].1 as f64;
            velocities.push(dv / dt);
        }
    }
    
    if velocities.len() < 2 {
        return 0.0;
    }
    
    // Calculate acceleration as change in velocity
    let avg_velocity_early: f64 = velocities.iter().take(velocities.len() / 2).sum::<f64>() / (velocities.len() / 2) as f64;
    let avg_velocity_late: f64 = velocities.iter().skip(velocities.len() / 2).sum::<f64>() / (velocities.len() - velocities.len() / 2) as f64;
    
    let time_window = (values[values.len() - 1].0 - values[0].0) as f64 / 1000.0 / 2.0;
    if time_window > 0.1 {
        (avg_velocity_late - avg_velocity_early) / time_window
    } else {
        0.0
    }
}

/// Linear regression prediction for future gap
fn linear_regression_prediction(history: &VecDeque<(i64, u64)>, horizon_sec: f64) -> u64 {
    if history.len() < 3 {
        return 0;
    }
    
    let values: Vec<(f64, f64)> = history.iter()
        .map(|(ts, gap)| (*ts as f64 / 1000.0, *gap as f64))
        .collect();
    
    let n = values.len() as f64;
    let sum_x: f64 = values.iter().map(|(x, _)| x).sum();
    let sum_y: f64 = values.iter().map(|(_, y)| y).sum();
    let sum_xy: f64 = values.iter().map(|(x, y)| x * y).sum();
    let sum_x2: f64 = values.iter().map(|(x, _)| x * x).sum();
    
    let denominator = n * sum_x2 - sum_x * sum_x;
    if denominator.abs() < 1e-10 {
        return values.last().unwrap().1 as u64;
    }
    
    let slope = (n * sum_xy - sum_x * sum_y) / denominator;
    let intercept = (sum_y - slope * sum_x) / n;
    
    // Predict at current time + horizon
    let last_time = values.last().unwrap().0;
    let predicted_time = last_time + horizon_sec;
    let predicted_value = slope * predicted_time + intercept;
    
    predicted_value.max(0.0) as u64
}
