//! Examples and properties of the shared timer.

use app_core::Timer;
use proptest::prelude::*;

const MINUTE: u64 = 60_000;

#[test]
fn starts_ready_and_waits_for_an_event() {
    let timer = Timer::default();
    assert_eq!(timer, Timer::new());
    assert_eq!(timer.status(5), "Ready");
    assert_eq!(timer.action(), "Start");
    assert!(!timer.running());
    assert_eq!(timer.next_change(5), None);
}

#[test]
fn counts_only_while_running() {
    let mut timer = Timer::new();
    timer.toggle(1_000);
    assert!(timer.running());
    assert_eq!(timer.action(), "Pause");
    assert_eq!(timer.status(1_000), "Running · 0 min");
    assert_eq!(timer.status(1_000 + 3 * MINUTE), "Running · 3 min");
    timer.toggle(1_000 + 3 * MINUTE);
    assert_eq!(timer.status(100 * MINUTE), "Paused · 3 min");
    assert_eq!(timer.next_change(100 * MINUTE), None);
    timer.toggle(100 * MINUTE);
    assert_eq!(timer.status(101 * MINUTE), "Running · 4 min");
}

#[test]
fn an_absence_holds_the_timer_and_a_return_resumes_it() {
    let mut timer = Timer::new();
    timer.toggle(0);
    timer.set_present(2 * MINUTE, false);
    assert_eq!(timer.status(90 * MINUTE), "Waiting for your return · 2 min");
    assert_eq!(timer.next_change(90 * MINUTE), None);
    timer.set_present(90 * MINUTE, true);
    assert_eq!(timer.status(91 * MINUTE), "Running · 3 min");
}

#[test]
fn returning_does_not_start_a_paused_timer() {
    let mut timer = Timer::new();
    timer.set_present(0, false);
    timer.set_present(MINUTE, true);
    assert_eq!(timer.elapsed(9 * MINUTE), 0);
    assert!(!timer.running());
}

#[test]
fn reset_stops_and_clears() {
    let mut timer = Timer::new();
    timer.toggle(0);
    timer.reset();
    assert_eq!(timer, Timer::new());
    timer.toggle(MINUTE);
    timer.toggle(3 * MINUTE);
    timer.reset();
    assert_eq!(timer.status(9 * MINUTE), "Ready");
}

#[test]
fn next_change_lands_on_the_next_minute() {
    let mut timer = Timer::new();
    timer.toggle(500);
    assert_eq!(timer.next_change(500), Some(MINUTE));
    assert_eq!(timer.next_change(500 + MINUTE - 1), Some(1));
    assert_eq!(timer.next_change(500 + MINUTE), Some(MINUTE));
}

#[derive(Debug, Clone, Copy)]
enum Step {
    Toggle,
    Present(bool),
}

proptest! {
    /// The timer equals the time spent both running and present.
    #[test]
    fn elapsed_matches_a_simple_model(
        steps in proptest::collection::vec(
            (0_u64..10 * MINUTE, prop_oneof![
                Just(Step::Toggle),
                any::<bool>().prop_map(Step::Present),
            ]),
            0..40,
        ),
    ) {
        let mut timer = Timer::new();
        let (mut now, mut expected, mut running, mut present) = (0, 0, false, true);
        for (wait, step) in steps {
            now += wait;
            if running && present {
                expected += wait;
            }
            prop_assert_eq!(timer.elapsed(now), expected);
            match step {
                Step::Toggle => {
                    running = !running;
                    timer.toggle(now);
                }
                Step::Present(value) => {
                    present = value;
                    timer.set_present(now, value);
                }
            }
            prop_assert_eq!(timer.elapsed(now), expected);
            prop_assert_eq!(timer.running(), running);
            prop_assert_eq!(timer.next_change(now).is_some(), running && present);
        }
    }

    /// The text stays the same until the promised moment, then changes.
    #[test]
    fn status_changes_exactly_when_promised(start in 0_u64..MINUTE, later in 0_u64..90 * MINUTE) {
        let mut timer = Timer::new();
        timer.toggle(start);
        let now = start + later;
        let wait = timer.next_change(now).unwrap_or(0);
        prop_assert!(wait > 0);
        prop_assert_eq!(timer.status(now), timer.status(now + wait - 1));
        prop_assert_ne!(timer.status(now), timer.status(now + wait));
    }

    /// A clock that runs backwards must neither panic nor lose time.
    #[test]
    fn any_clock_is_accepted(times in proptest::collection::vec(any::<u64>(), 1..20)) {
        let mut timer = Timer::new();
        let mut last = 0;
        for now in times {
            timer.toggle(now);
            prop_assert!(timer.elapsed(now) >= last);
            last = timer.elapsed(now);
        }
    }
}
