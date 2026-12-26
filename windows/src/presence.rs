//! Reasons nobody could see the desktop, from session and power notifications.

/// A session or power transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The session reached the console or a remote client.
    Connected,
    /// The session left the console or remote client, e.g. a user switch.
    Disconnected,
    /// The workstation locked.
    Locked,
    /// The workstation unlocked.
    Unlocked,
    /// The system is about to sleep or hibernate.
    Suspending,
    /// The system resumed.
    Resumed,
    /// The console display turned off.
    DisplayOff,
    /// The console display turned on or dimmed.
    DisplayOn,
}

impl Change {
    /// Every transition, each departure before its return.
    pub const ALL: [Self; 8] = [
        Self::Disconnected,
        Self::Connected,
        Self::Locked,
        Self::Unlocked,
        Self::Suspending,
        Self::Resumed,
        Self::DisplayOff,
        Self::DisplayOn,
    ];
}

/// Reasons nobody could see the desktop, as a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Absence(u8);

impl Absence {
    /// The system is suspending.
    pub const SUSPENDED: Self = Self(1);
    /// The console display is off.
    pub const DISPLAY_OFF: Self = Self(1 << 1);
    /// The workstation is locked.
    pub const LOCKED: Self = Self(1 << 2);
    /// The session is not attached to the console or a remote client.
    pub const DISCONNECTED: Self = Self(1 << 3);

    /// Whether no reason applies, so someone may be looking.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Add or remove `reason`.
    pub const fn set(&mut self, reason: Self, applies: bool) {
        if applies {
            self.0 |= reason.0;
        } else {
            self.0 &= !reason.0;
        }
    }

    /// Record a transition.
    pub const fn apply(&mut self, change: Change) {
        let (reason, applies) = match change {
            Change::Connected => (Self::DISCONNECTED, false),
            Change::Disconnected => (Self::DISCONNECTED, true),
            Change::Locked => (Self::LOCKED, true),
            Change::Unlocked => (Self::LOCKED, false),
            Change::Suspending => (Self::SUSPENDED, true),
            Change::Resumed => (Self::SUSPENDED, false),
            Change::DisplayOff => (Self::DISPLAY_OFF, true),
            Change::DisplayOn => (Self::DISPLAY_OFF, false),
        };
        self.set(reason, applies);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_absence_ends_only_with_its_own_return() {
        let pairs = [
            (Change::Disconnected, Change::Connected),
            (Change::Locked, Change::Unlocked),
            (Change::Suspending, Change::Resumed),
            (Change::DisplayOff, Change::DisplayOn),
        ];
        for (away, back) in pairs {
            let mut absence = Absence::default();
            absence.apply(away);
            for (_, other) in pairs.into_iter().filter(|(_, other)| *other != back) {
                absence.apply(other);
                assert!(!absence.is_empty(), "{away:?} outlasts {other:?}");
            }
            absence.apply(back);
            assert!(absence.is_empty(), "{back:?}");
        }
    }

    #[test]
    fn overlapping_reasons_all_count() {
        let mut absence = Absence::default();
        for change in Change::ALL {
            absence.apply(change);
        }
        assert!(absence.is_empty(), "each return follows its departure");
        absence.apply(Change::Locked);
        absence.apply(Change::DisplayOff);
        absence.apply(Change::Unlocked);
        assert!(!absence.is_empty());
        absence.apply(Change::DisplayOn);
        assert!(absence.is_empty());
    }
}
