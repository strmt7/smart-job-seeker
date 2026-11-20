use serde::Deserialize;
use serde_json::{json, Value};
use waypoint_inference::generation_profile::{maximum_thinking, GenerationProfile};

#[derive(Deserialize)]
struct ModelMetadata {
    model: String,
    details: Value,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let metadata: ModelMetadata = serde_json::from_reader(std::io::stdin().lock())?;
    let profile = GenerationProfile::for_model(&metadata.model);
    profile.validate_details(&metadata.details)?;
    let thinking = maximum_thinking(&metadata.details)?;
    if thinking == false {
        return Err("The selected model does not expose native thinking".into());
    }
    println!(
        "{}",
        json!({
            "think": thinking,
            "context_length": profile.context_tokens(),
            "options": profile.options(true, profile.generation_budget(0, true)),
        })
    );
    Ok(())
}
