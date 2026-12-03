//! Power profiles, which modes switch between (and the Control Center shows).

use crate::{
    model::{DeckError, Result},
    platform::power::{self, PowerProfiles},
};

#[tauri::command]
pub async fn power_profiles() -> Option<PowerProfiles> {
    power::profiles().await
}

#[tauri::command]
pub async fn set_power_profile(profile: String) -> Result<()> {
    if !matches!(profile.as_str(), "power-saver" | "balanced" | "performance") {
        return Err(DeckError::new("power", "Unknown power profile."));
    }
    power::set_profile(&profile).await
}
