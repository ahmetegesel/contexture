//! The test stops' hold ends on the wall clock: a fake slow sleep clock still ends the hold at
//! 120 s by its slices, the exact clock keeps 10 ms slices, a zero hold sleeps never, and a short
//! real-clock hold ends on every platform.

#![cfg(test)]

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ctx_storage::sys::hold_by_clock;
use ctx_storage::TEST_STOP_HOLD;

const SLICE: Duration = Duration::from_millis(10);

#[test]
fn a_hold_ends_at_one_hundred_twenty_seconds_on_a_slow_sleep_clock() {
    let base = Instant::now();

    // slow clock: every requested slice is at most 10 ms and advances the fake clock tenfold
    let elapsed = Rc::new(Cell::new(Duration::ZERO));
    let calls = Rc::new(Cell::new(0u32));
    let now_elapsed = Rc::clone(&elapsed);
    let now = move || base + now_elapsed.get();
    let sleep_elapsed = Rc::clone(&elapsed);
    let sleep_calls = Rc::clone(&calls);
    let sleep = move |slice: Duration| {
        assert!(
            slice <= SLICE,
            "a requested slice stayed within 10 ms: {slice:?}"
        );
        sleep_calls.set(sleep_calls.get() + 1);
        sleep_elapsed.set(sleep_elapsed.get() + slice * 10);
    };
    hold_by_clock(TEST_STOP_HOLD, now, sleep);
    let total = elapsed.get();
    let n = calls.get();
    assert!(
        total >= TEST_STOP_HOLD,
        "the hold ended at or after 120 s: {total:?}"
    );
    assert!(
        total < TEST_STOP_HOLD + Duration::from_millis(100),
        "the hold ended under 120 s + 100 ms: {total:?}"
    );
    assert!(
        (1_190..=1_210).contains(&n),
        "tenfold slow slices took about 1,200 sleeps, not 12,000: {n}"
    );

    // exact clock: sleeps run the slice they were asked for, so 10 ms slices need 12,000 calls
    let elapsed = Rc::new(Cell::new(Duration::ZERO));
    let calls = Rc::new(Cell::new(0u32));
    let now_elapsed = Rc::clone(&elapsed);
    let now = move || base + now_elapsed.get();
    let sleep_elapsed = Rc::clone(&elapsed);
    let sleep_calls = Rc::clone(&calls);
    let sleep = move |slice: Duration| {
        assert!(
            slice <= SLICE,
            "a requested slice stayed within 10 ms: {slice:?}"
        );
        sleep_calls.set(sleep_calls.get() + 1);
        sleep_elapsed.set(sleep_elapsed.get() + slice);
    };
    hold_by_clock(TEST_STOP_HOLD, now, sleep);
    let total = elapsed.get();
    let n = calls.get();
    assert!(
        total >= TEST_STOP_HOLD,
        "the hold ended at or after 120 s: {total:?}"
    );
    assert!(
        total < TEST_STOP_HOLD + Duration::from_millis(100),
        "the hold ended under 120 s + 100 ms: {total:?}"
    );
    assert!(
        (11_990..=12_001).contains(&n),
        "the exact 10 ms slices took about 12,000 sleeps: {n}"
    );

    // zero hold returns without sleeping
    let zero_sleeps = Rc::new(Cell::new(0u32));
    let counter = Rc::clone(&zero_sleeps);
    let now = move || base;
    let sleep = move |_slice: Duration| {
        counter.set(counter.get() + 1);
    };
    hold_by_clock(Duration::ZERO, now, sleep);
    assert_eq!(zero_sleeps.get(), 0, "a zero hold never sleeps");
}

#[test]
fn a_short_hold_ends_on_the_real_clock_on_every_platform() {
    for ms in [30u64, 40, 50] {
        let hold = Duration::from_millis(ms);
        let start = Instant::now();
        hold_by_clock(hold, Instant::now, std::thread::sleep);
        let elapsed = start.elapsed();
        assert!(
            elapsed >= hold,
            "a {ms} ms hold returned after at least its hold: {elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_secs(1),
            "a {ms} ms hold returned under one second: {elapsed:?}"
        );
    }
}
