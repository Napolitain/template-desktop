//! Behavior shared by the desktop adapters: a small timer that counts only
//! while someone is present.
//!
//! The core never reads a clock or talks to the system. Each adapter passes in
//! what happened and when, shows [`Timer::status`], and calls again after
//! [`Timer::next_change`]. Replace the timer with your app's own logic.

pub mod settings;

const MINUTE: u64 = 60_000;

/// Counts time while it is running and someone is present.
///
/// All times are milliseconds from one monotonic clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timer {
    /// Time counted before `since`.
    counted: u64,
    /// When the current uninterrupted stretch began.
    since: Option<u64>,
    running: bool,
    present: bool,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

impl Timer {
    /// A stopped timer that assumes someone is present.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            counted: 0,
            since: None,
            running: false,
            present: true,
        }
    }

    /// Start or pause.
    pub const fn toggle(&mut self, now: u64) {
        self.running = !self.running;
        self.settle(now);
    }

    /// Record whether someone can see the desktop. Locking the screen or
    /// sleeping holds a running timer until they return.
    pub const fn set_present(&mut self, now: u64, present: bool) {
        self.present = present;
        self.settle(now);
    }

    /// Stop and count from zero again.
    pub const fn reset(&mut self) {
        self.counted = 0;
        self.since = None;
        self.running = false;
    }

    /// Bank the time counted so far, then keep counting only if allowed.
    const fn settle(&mut self, now: u64) {
        self.counted = self.elapsed(now);
        self.since = if self.running && self.present {
            Some(now)
        } else {
            None
        };
    }

    /// Milliseconds counted up to `now`.
    #[must_use]
    pub const fn elapsed(&self, now: u64) -> u64 {
        match self.since {
            Some(since) => self.counted.saturating_add(now.saturating_sub(since)),
            None => self.counted,
        }
    }

    /// Whether the user started the timer, even if it is being held.
    #[must_use]
    pub const fn running(&self) -> bool {
        self.running
    }

    /// Text for the menu and the window.
    #[must_use]
    pub fn status(&self, now: u64) -> String {
        let state = match (self.running, self.present) {
            (true, true) => "Running",
            (true, false) => "Waiting for your return",
            (false, _) if self.counted == 0 => return "Ready".into(),
            (false, _) => "Paused",
        };
        format!("{state} · {} min", self.elapsed(now) / MINUTE)
    }

    /// Text for the control that calls [`Timer::toggle`].
    #[must_use]
    pub const fn action(&self) -> &'static str {
        if self.running { "Pause" } else { "Start" }
    }

    /// Milliseconds until [`Timer::status`] changes by itself, or `None` when
    /// only an event can change it.
    #[must_use]
    pub fn next_change(&self, now: u64) -> Option<u64> {
        self.since.map(|_| MINUTE - self.elapsed(now) % MINUTE)
    }
}
