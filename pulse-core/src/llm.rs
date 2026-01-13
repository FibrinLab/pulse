use serde_json::json;
use std::env;

/// Generate an intelligent explanation for AI recommendations using OpenAI API
/// Returns a natural language explanation of the recommendation
pub async fn generate_explanation(
    recommendation: &str,
    block_gap: u64,
    predicted_gap: u64,
    gap_velocity: f64,
    congestion_probability: f64,
    registry_size: u64,
) -> String {
    // Get API key from environment variable (optional - falls back to placeholder if not set)
    let api_key = env::var("OPENAI_API_KEY").unwrap_or_default();
    
    if api_key.is_empty() {
        // Fallback to a simple template-based explanation if no API key
        return generate_fallback_explanation(
            recommendation,
            block_gap,
            predicted_gap,
            gap_velocity,
            congestion_probability,
        );
    }

    // Construct the prompt
    let prompt = format!(
        r#"You are an AI assistant analyzing blockchain network congestion data for MultiversX Supernova.

Current Network Metrics:
- Current Block Gap: {} blocks (difference between proposed and executed blocks)
- Predicted Block Gap (15s ahead): {} blocks
- Gap Velocity: {:.2} blocks/second (positive = gap growing)
- Congestion Probability: {:.1}%
- Registry Size: {} unmatched blocks

AI Recommendation: {}

Generate a concise, technical explanation (2-3 sentences) explaining WHY this recommendation was made. 
Focus on the key metrics driving the decision. Be specific with numbers.
Use technical but clear language suitable for blockchain developers and autonomous agents.

Format: Start with the recommendation, then explain the reasoning."#,
        block_gap,
        predicted_gap,
        gap_velocity,
        congestion_probability * 100.0,
        registry_size,
        recommendation
    );

    // Make API call to OpenAI
    let client = reqwest::Client::new();
    let response = client
        .post("https://api.openai.com/v1/chat/completions")
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&json!({
            "model": "gpt-4o-mini",
            "messages": [
                {
                    "role": "system",
                    "content": "You are a technical AI assistant that provides concise, accurate explanations of blockchain network congestion analysis."
                },
                {
                    "role": "user",
                    "content": prompt
                }
            ],
            "max_tokens": 150,
            "temperature": 0.7
        }))
        .send()
        .await;

    match response {
        Ok(resp) => {
            if resp.status().is_success() {
                match resp.json::<serde_json::Value>().await {
                    Ok(data) => {
                        if let Some(choices) = data["choices"].as_array() {
                            if let Some(first_choice) = choices.get(0) {
                                if let Some(content) = first_choice["message"]["content"].as_str() {
                                    return content.trim().to_string();
                                }
                            }
                        }
                        generate_fallback_explanation(recommendation, block_gap, predicted_gap, gap_velocity, congestion_probability)
                    }
                    Err(_) => generate_fallback_explanation(recommendation, block_gap, predicted_gap, gap_velocity, congestion_probability),
                }
            } else {
                generate_fallback_explanation(recommendation, block_gap, predicted_gap, gap_velocity, congestion_probability)
            }
        }
        Err(_) => generate_fallback_explanation(recommendation, block_gap, predicted_gap, gap_velocity, congestion_probability),
    }
}

/// Fallback explanation generator (used when API key is not set or API call fails)
fn generate_fallback_explanation(
    recommendation: &str,
    block_gap: u64,
    predicted_gap: u64,
    gap_velocity: f64,
    congestion_probability: f64,
) -> String {
    match recommendation {
        "PAUSE" => {
            format!(
                "PAUSE recommended: Block gap is {} blocks and {} at {:.2} blk/s. Predicted to reach {} blocks in 15 seconds. Congestion probability: {:.1}%. Wait for conditions to improve before executing transactions.",
                block_gap,
                if gap_velocity > 0.0 { "increasing" } else { "decreasing" },
                gap_velocity.abs(),
                predicted_gap,
                congestion_probability * 100.0
            )
        }
        "WAIT" => {
            format!(
                "WAIT recommended: Block gap is {} blocks (predicted: {} blocks). Gap velocity: {:.2} blk/s. Congestion probability: {:.1}%. Monitor conditions before proceeding.",
                block_gap,
                predicted_gap,
                gap_velocity,
                congestion_probability * 100.0
            )
        }
        "EXECUTE" => {
            format!(
                "EXECUTE recommended: Network conditions are favorable. Block gap: {} blocks (predicted: {} blocks), stable velocity ({:.2} blk/s), low congestion probability ({:.1}%). Safe to proceed with transactions.",
                block_gap,
                predicted_gap,
                gap_velocity,
                congestion_probability * 100.0
            )
        }
        _ => format!("Recommendation: {}. Block gap: {} blocks, predicted: {} blocks, velocity: {:.2} blk/s, congestion: {:.1}%.", recommendation, block_gap, predicted_gap, gap_velocity, congestion_probability * 100.0),
    }
}
