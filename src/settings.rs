//! Per-user preferences. Native adapters own storage, menus and timers.

/// Stable storage key for the update preference.
pub const AUTOMATIC_UPDATES: &str = "AutomaticUpdates";
/// Menu item that controls background checks.
pub const AUTOMATIC_UPDATES_LABEL: &str = "Automatic updates";
/// Shown when the native store rejects a change.
pub const SAVE_FAILED: &str = "Could not save setting";

/// Preferences for this installation. A missing value keeps its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    automatic_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            automatic_updates: true,
        }
    }
}

impl Settings {
    /// Whether to schedule checks at startup and once a day.
    #[must_use]
    pub const fn automatic_updates(&self) -> bool {
        self.automatic_updates
    }

    /// Apply a saved preference. Call only after a successful read or write.
    pub const fn set_automatic_updates(&mut self, enabled: bool) {
        self.automatic_updates = enabled;
    }

    /// An explicit request always works, even after a timer was cancelled.
    #[must_use]
    pub const fn allows_check(&self, manual: bool) -> bool {
        manual || self.automatic_updates
    }
}
