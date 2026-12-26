//! Entry points for the C++ and Objective-C++ adapters. CXX owns the
//! cross-language calling convention. Keep this file free of behavior.
struct Timer(app_core::Timer);

fn new_timer() -> Box<Timer> {
    Box::new(Timer(app_core::Timer::new()))
}

impl Timer {
    const fn toggle(&mut self, now: u64) {
        self.0.toggle(now);
    }
    const fn set_present(&mut self, now: u64, present: bool) {
        self.0.set_present(now, present);
    }
    const fn reset(&mut self) {
        self.0.reset();
    }
    const fn running(&self) -> bool {
        self.0.running()
    }
    fn status(&self, now: u64) -> String {
        self.0.status(now)
    }
    fn action(&self) -> String {
        self.0.action().into()
    }
    /// Zero means that only an event can change the status.
    fn next_change(&self, now: u64) -> u64 {
        self.0.next_change(now).unwrap_or(0)
    }
}

#[cxx::bridge(namespace = "core")]
mod ffi {
    extern "Rust" {
        type Timer;
        fn new_timer() -> Box<Timer>;
        fn toggle(self: &mut Timer, now: u64);
        fn set_present(self: &mut Timer, now: u64, present: bool);
        fn reset(self: &mut Timer);
        fn running(self: &Timer) -> bool;
        fn status(self: &Timer, now: u64) -> String;
        fn action(self: &Timer) -> String;
        fn next_change(self: &Timer, now: u64) -> u64;
    }
}
