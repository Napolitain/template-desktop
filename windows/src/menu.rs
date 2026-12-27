//! Notification-area menu contents and the updater's menu state.

use app_core::settings::{AUTOMATIC_UPDATES_LABEL, SAVE_FAILED, Settings};

/// Actions the menu can send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Command {
    /// Show the window.
    Open = 1,
    /// Start or pause the timer.
    Toggle = 2,
    /// Quit Template.
    Quit = 3,
    /// Check for, or finish installing, a release update.
    Updates = 4,
    /// Clear the timer.
    Reset = 5,
    /// Start or stop automatic checks.
    ToggleAutomatic = 6,
}

impl Command {
    /// The command for a menu identifier, if any.
    #[must_use]
    pub const fn from_id(id: u32) -> Option<Self> {
        match id {
            1 => Some(Self::Open),
            2 => Some(Self::Toggle),
            3 => Some(Self::Quit),
            4 => Some(Self::Updates),
            5 => Some(Self::Reset),
            6 => Some(Self::ToggleAutomatic),
            _ => None,
        }
    }
}

/// One line of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// Disabled informational text.
    Label(String),
    /// A clickable item, possibly disabled.
    Action {
        /// What the item does.
        command: Command,
        /// Item text.
        text: String,
        /// Whether the item can be chosen.
        enabled: bool,
        /// Whether to show a checkmark.
        checked: bool,
    },
    /// A divider.
    Separator,
}

/// Build the menu. `status` and `toggle` come from the shared core. Release
/// builds pass their updater state.
#[must_use]
pub fn entries(name: &str, status: &str, toggle: &str, updates: Option<Updates>) -> Vec<Entry> {
    let action = |command, text: &str| Entry::Action {
        command,
        text: text.into(),
        enabled: true,
        checked: false,
    };
    let mut menu = vec![
        Entry::Label(status.into()),
        Entry::Separator,
        action(Command::Open, &format!("Open {name}")),
        action(Command::Toggle, toggle),
        action(Command::Reset, "Reset"),
        Entry::Separator,
    ];
    if let Some(updates) = updates {
        menu.push(Entry::Action {
            command: Command::ToggleAutomatic,
            text: AUTOMATIC_UPDATES_LABEL.into(),
            enabled: true,
            checked: updates.settings.automatic_updates(),
        });
        if updates.save_failed {
            menu.push(Entry::Label(SAVE_FAILED.into()));
        }
        menu.push(Entry::Action {
            command: Command::Updates,
            text: updates.label().into(),
            enabled: updates.state != State::Checking,
            checked: false,
        });
    }
    menu.push(action(Command::Quit, &format!("Quit {name}")));
    menu
}

/// Result of one update attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Outcome {
    /// The installed version is the latest.
    Current = 0,
    /// A newer release replaced the executable.
    Installed = 1,
    /// Another update holds the install lock.
    Busy = 2,
    /// The check, download, verification or install failed.
    Failed = 3,
}

impl Outcome {
    /// Console message for `--check-for-updates`, and whether it succeeded.
    #[must_use]
    pub const fn report(self) -> (&'static str, bool) {
        match self {
            Self::Current => ("Up to date.", true),
            Self::Installed => ("Installed new release.", true),
            Self::Busy => ("Another update is in progress.", false),
            Self::Failed => ("Update failed.", false),
        }
    }

    /// Decode an outcome sent between threads.
    #[must_use]
    pub const fn from_code(code: usize) -> Self {
        match code {
            0 => Self::Current,
            1 => Self::Installed,
            2 => Self::Busy,
            _ => Self::Failed,
        }
    }
}

/// The updater's menu state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Updates {
    /// Last successfully loaded or saved preferences.
    pub settings: Settings,
    /// Whether the last attempt to save failed.
    pub save_failed: bool,
    state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    /// No check has finished yet.
    #[default]
    Idle,
    /// A check is running.
    Checking,
    /// The last check ended with this outcome.
    Done(Outcome),
}

/// What a menu click or the daily timer should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Nothing; a check is already running or an update waits for a restart.
    Ignore,
    /// Start a background check.
    Check,
    /// Relaunch into the installed update.
    Restart,
}

impl Updates {
    /// Start idle with this user's preferences.
    #[must_use]
    pub const fn new(settings: Settings) -> Self {
        Self {
            settings,
            save_failed: false,
            state: State::Idle,
        }
    }

    /// Menu text.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self.state {
            State::Idle => "Check for Updates…",
            State::Checking => "Checking for Updates…",
            State::Done(Outcome::Installed) => "Restart to Finish Update",
            State::Done(Outcome::Current) => "Up to Date · Check Again",
            State::Done(Outcome::Busy) => "Update in Progress · Check Again",
            State::Done(Outcome::Failed) => "Update Unavailable · Retry",
        }
    }

    /// Whether an installed update waits for a restart.
    #[must_use]
    pub const fn installed(self) -> bool {
        matches!(self.state, State::Done(Outcome::Installed))
    }

    /// Handle a check request. Manual requests restart into an installed update.
    pub const fn request(&mut self, manual: bool) -> Request {
        if self.installed() {
            return if manual {
                Request::Restart
            } else {
                Request::Ignore
            };
        }
        if matches!(self.state, State::Checking) || !self.settings.allows_check(manual) {
            return Request::Ignore;
        }
        self.state = State::Checking;
        Request::Check
    }

    /// Record a finished check.
    pub const fn finish(&mut self, outcome: Outcome) {
        self.state = State::Done(outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(menu: &[Entry]) -> Vec<String> {
        menu.iter()
            .map(|entry| match entry {
                Entry::Label(text) => format!("({text})"),
                Entry::Action { text, enabled, .. } => {
                    if *enabled {
                        text.clone()
                    } else {
                        format!("[{text}]")
                    }
                }
                Entry::Separator => "-".into(),
            })
            .collect()
    }

    #[test]
    fn development_menu_has_no_updates() {
        let menu = entries("Template Dev", "Ready", "Start", None);
        assert_eq!(
            texts(&menu),
            [
                "(Ready)",
                "-",
                "Open Template Dev",
                "Start",
                "Reset",
                "-",
                "Quit Template Dev"
            ]
        );
    }

    #[test]
    fn release_menu_adds_updates() {
        let mut updates = Updates::default();
        assert_eq!(updates.request(false), Request::Check);
        let menu = entries("Template", "Ready", "Start", Some(updates));
        assert!(matches!(
            menu[6],
            Entry::Action {
                command: Command::ToggleAutomatic,
                checked: true,
                enabled: true,
                ..
            }
        ));
        assert_eq!(
            texts(&menu)[6..],
            [
                "Automatic updates",
                "[Checking for Updates…]",
                "Quit Template"
            ]
        );
        let commands: Vec<_> = menu
            .iter()
            .filter_map(|entry| match entry {
                Entry::Action { command, .. } => Some(*command),
                _ => None,
            })
            .collect();
        for command in &commands {
            assert_eq!(Command::from_id(*command as u32), Some(*command));
        }
        assert_eq!(commands.len(), 6);
        assert_eq!(Command::from_id(0), None);
    }

    #[test]
    fn updater_labels_and_requests_follow_each_outcome() {
        let mut updates = Updates::default();
        assert_eq!(updates.label(), "Check for Updates…");
        assert_eq!(updates.request(false), Request::Check);
        assert_eq!(updates.request(true), Request::Ignore);
        for (outcome, label) in [
            (Outcome::Current, "Up to Date · Check Again"),
            (Outcome::Busy, "Update in Progress · Check Again"),
            (Outcome::Failed, "Update Unavailable · Retry"),
        ] {
            assert_eq!(Outcome::from_code(outcome as usize), outcome);
            updates.finish(outcome);
            assert_eq!(updates.label(), label);
            assert!(!updates.installed());
            assert_eq!(updates.request(true), Request::Check);
        }
    }

    #[test]
    fn an_installed_update_waits_for_a_manual_restart() {
        assert_eq!(Outcome::Current.report(), ("Up to date.", true));
        assert_eq!(
            Outcome::Installed.report(),
            ("Installed new release.", true)
        );
        assert_eq!(
            Outcome::Busy.report(),
            ("Another update is in progress.", false)
        );
        assert_eq!(Outcome::Failed.report(), ("Update failed.", false));
        let mut updates = Updates::default();
        assert_eq!(updates.request(true), Request::Check);
        updates.finish(Outcome::Installed);
        assert_eq!(
            Outcome::from_code(Outcome::Installed as usize),
            Outcome::Installed
        );
        assert_eq!(Outcome::from_code(99), Outcome::Failed);
        assert_eq!(updates.label(), "Restart to Finish Update");
        assert!(updates.installed());
        assert_eq!(updates.request(false), Request::Ignore);
        assert_eq!(updates.request(true), Request::Restart);
    }

    #[test]
    fn disabled_checks_allow_manual_updates_and_restarts() {
        let mut settings = Settings::default();
        settings.set_automatic_updates(false);
        let mut updates = Updates::new(settings);
        assert_eq!(updates.request(false), Request::Ignore);
        let menu = entries("Template", "Ready", "Start", Some(updates));
        assert!(matches!(
            menu[6],
            Entry::Action {
                command: Command::ToggleAutomatic,
                checked: false,
                enabled: true,
                ..
            }
        ));
        assert_eq!(texts(&menu)[7], "Check for Updates…");
        assert_eq!(updates.request(true), Request::Check);
        updates.finish(Outcome::Installed);
        assert_eq!(updates.request(false), Request::Ignore);
        assert_eq!(updates.request(true), Request::Restart);
    }

    #[test]
    fn failed_writes_keep_the_last_choice_visible() {
        let mut updates = Updates::new(Settings::default());
        updates.save_failed = true;
        let menu = entries("Template", "Ready", "Start", Some(updates));
        assert!(matches!(menu[6], Entry::Action { checked: true, .. }));
        assert_eq!(texts(&menu)[7], "(Could not save setting)");
    }
}
