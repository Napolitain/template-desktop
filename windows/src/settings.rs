//! Per-user preferences for the current build identity.

use crate::flavor::Flavor;
use crate::win;
use app_core::settings::{AUTOMATIC_UPDATES, Settings};

pub fn load(flavor: Flavor) -> Settings {
    let mut settings = Settings::default();
    match win::user_dword(&flavor.settings_key(), AUTOMATIC_UPDATES) {
        Ok(None) => {}
        Ok(Some(value)) => settings.set_automatic_updates(value == 1),
        Err(_) => settings.set_automatic_updates(false),
    }
    settings
}

pub fn save_automatic_updates(flavor: Flavor, enabled: bool) -> bool {
    win::set_user_dword(
        &flavor.settings_key(),
        AUTOMATIC_UPDATES,
        u32::from(enabled),
    )
}
