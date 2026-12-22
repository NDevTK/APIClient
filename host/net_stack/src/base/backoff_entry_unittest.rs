//! net/base/backoff_entry_unittest.cc at 159.0.8154.112, case for case. ShouldIgnoreFirstTwo constructs its entry
//! without a clock in Chrome, which reads base::TimeTicks::Now; this entry always takes one, so it is given a
//! test clock at its default.

use std::cell::Cell;
use std::rc::Rc;

use super::backoff_entry::{BackoffEntry, Policy};
use super::time::{TickClock, TimeDelta, TimeTicks};

const BASE_POLICY: Policy = Policy {
    num_errors_to_ignore: 0,
    initial_delay_ms: 1000,
    multiply_factor: 2.0,
    jitter_factor: 0.0,
    maximum_backoff_ms: 20000,
    entry_lifetime_ms: 2000,
    always_use_initial_delay: false,
};

#[derive(Default)]
struct TestTickClock {
    now_ticks: Cell<TimeTicks>,
}

impl TestTickClock {
    fn set_now(&self, now: TimeTicks) {
        self.now_ticks.set(now);
    }
}

impl TickClock for TestTickClock {
    fn now_ticks(&self) -> TimeTicks {
        self.now_ticks.get()
    }
}

fn ms(ms: i64) -> TimeDelta {
    TimeDelta::from_milliseconds(ms)
}

fn entry_with(policy: Policy) -> (Rc<TestTickClock>, BackoffEntry) {
    let now_ticks = Rc::new(TestTickClock::default());
    let entry = BackoffEntry::new(policy, now_ticks.clone());
    (now_ticks, entry)
}

#[test]
fn base_test() {
    let (_now_ticks, mut entry) = entry_with(BASE_POLICY);
    assert!(!entry.should_reject_request());
    assert_eq!(TimeDelta::default(), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert!(entry.should_reject_request());
    assert_eq!(ms(1000), entry.get_time_until_release());
}

#[test]
fn can_discard_never_expires() {
    let mut never_expires_policy = BASE_POLICY;
    never_expires_policy.entry_lifetime_ms = -1;
    let (now_ticks, never_expires) = entry_with(never_expires_policy);
    assert!(!never_expires.can_discard());
    now_ticks.set_now(TimeTicks::default() + TimeDelta::from_days(100));
    assert!(!never_expires.can_discard());
}

#[test]
fn can_discard() {
    let (now_ticks, mut entry) = entry_with(BASE_POLICY);
    assert!(!entry.can_discard());

    entry.inform_of_request(false);
    assert!(!entry.can_discard());

    now_ticks.set_now(entry.get_release_time() + ms(1));
    assert!(!entry.can_discard());
    now_ticks.set_now(entry.get_release_time() + ms(BASE_POLICY.maximum_backoff_ms + 1));
    assert!(entry.can_discard());

    now_ticks.set_now(entry.get_release_time() + ms(BASE_POLICY.entry_lifetime_ms - 1));
    entry.inform_of_request(true);
    assert!(!entry.can_discard());
    now_ticks.set_now(entry.get_release_time() + ms(BASE_POLICY.entry_lifetime_ms));
    assert!(entry.can_discard());
}

#[test]
fn can_discard_always_delay() {
    let mut always_delay_policy = BASE_POLICY;
    always_delay_policy.always_use_initial_delay = true;
    always_delay_policy.entry_lifetime_ms = 0;
    let (now_ticks, mut entry) = entry_with(always_delay_policy);

    now_ticks.set_now(entry.get_release_time() + ms(2000));
    assert!(entry.can_discard());

    entry.inform_of_request(true);
    assert!(!entry.can_discard());

    now_ticks.set_now(entry.get_release_time() + ms(1000));
    assert!(entry.can_discard());
}

#[test]
fn can_discard_not_stored() {
    let mut no_store_policy = BASE_POLICY;
    no_store_policy.entry_lifetime_ms = 0;
    let (_now_ticks, not_stored) = entry_with(no_store_policy);
    assert!(not_stored.can_discard());
}

#[test]
fn should_ignore_first_two() {
    let mut lenient_policy = BASE_POLICY;
    lenient_policy.num_errors_to_ignore = 2;
    let (_now_ticks, mut entry) = entry_with(lenient_policy);

    entry.inform_of_request(false);
    assert!(!entry.should_reject_request());
    entry.inform_of_request(false);
    assert!(!entry.should_reject_request());
    entry.inform_of_request(false);
    assert!(entry.should_reject_request());
}

#[test]
fn release_time_calculation() {
    let (now_ticks, mut entry) = entry_with(BASE_POLICY);

    let result = entry.get_release_time();
    assert_eq!(now_ticks.now_ticks(), result);

    entry.inform_of_request(false);
    assert_eq!(now_ticks.now_ticks() + ms(1000), entry.get_release_time());
    assert_eq!(ms(1000), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert_eq!(now_ticks.now_ticks() + ms(2000), entry.get_release_time());
    assert_eq!(ms(2000), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert_eq!(now_ticks.now_ticks() + ms(4000), entry.get_release_time());
    assert_eq!(ms(4000), entry.get_time_until_release());

    entry.inform_of_request(false);
    entry.inform_of_request(false);
    entry.inform_of_request(false);
    assert_eq!(now_ticks.now_ticks() + ms(20000), entry.get_release_time());
}

#[test]
fn release_time_calculation_always_delay() {
    let mut always_delay_policy = BASE_POLICY;
    always_delay_policy.always_use_initial_delay = true;
    always_delay_policy.num_errors_to_ignore = 2;
    let (_now_ticks, mut entry) = entry_with(always_delay_policy);

    assert_eq!(TimeDelta::default(), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert_eq!(ms(1000), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert_eq!(ms(1000), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert_eq!(ms(2000), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert_eq!(ms(4000), entry.get_time_until_release());

    for _ in 0..4 {
        entry.inform_of_request(false);
    }
    assert_eq!(ms(20000), entry.get_time_until_release());
}

#[test]
fn release_time_calculation_with_jitter() {
    for _ in 0..10 {
        let mut jittery_policy = BASE_POLICY;
        jittery_policy.jitter_factor = 0.2;
        let (now_ticks, mut entry) = entry_with(jittery_policy);

        entry.inform_of_request(false);
        entry.inform_of_request(false);
        entry.inform_of_request(false);
        let result = entry.get_release_time();
        assert!(now_ticks.now_ticks() + ms(3200) <= result);
        assert!(now_ticks.now_ticks() + ms(4000) >= result);
    }
}

#[test]
fn failure_then_success() {
    let (now_ticks, mut entry) = entry_with(BASE_POLICY);

    entry.inform_of_request(false);
    let release_time = entry.get_release_time();
    assert_eq!(TimeTicks::default() + ms(1000), release_time);

    now_ticks.set_now(release_time - ms(200));
    entry.inform_of_request(true);
    assert_eq!(release_time, entry.get_release_time());

    entry.inform_of_request(false);
    assert_eq!(release_time + ms(800), entry.get_release_time());
}

#[test]
fn failure_then_success_always_delay() {
    let mut always_delay_policy = BASE_POLICY;
    always_delay_policy.always_use_initial_delay = true;
    always_delay_policy.num_errors_to_ignore = 1;
    let (now_ticks, mut entry) = entry_with(always_delay_policy);

    entry.inform_of_request(false);
    assert_eq!(ms(1000), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert_eq!(ms(2000), entry.get_time_until_release());
    now_ticks.set_now(entry.get_release_time() + ms(2000));

    entry.inform_of_request(true);
    assert_eq!(ms(1000), entry.get_time_until_release());

    entry.inform_of_request(false);
    assert_eq!(ms(2000), entry.get_time_until_release());
    now_ticks.set_now(entry.get_release_time() + ms(2000));
}

#[test]
fn retain_custom_horizon() {
    let (now_ticks, mut custom) = entry_with(BASE_POLICY);
    let custom_horizon = TimeTicks::default() + TimeDelta::from_days(3);
    custom.set_custom_release_time(custom_horizon);
    custom.inform_of_request(false);
    custom.inform_of_request(true);
    now_ticks.set_now(TimeTicks::default() + TimeDelta::from_days(2));
    custom.inform_of_request(false);
    custom.inform_of_request(true);
    assert_eq!(custom_horizon, custom.get_release_time());

    now_ticks.set_now(TimeTicks::default() + TimeDelta::from_days(3));
    custom.inform_of_request(false);
    assert_eq!(
        TimeTicks::default() + TimeDelta::from_days(3) + ms(1000),
        custom.get_release_time()
    );
}

#[test]
fn retain_custom_horizon_when_initial_errors_ignored() {
    let mut lenient_policy = BASE_POLICY;
    lenient_policy.num_errors_to_ignore = 1;
    let (_now_ticks, mut custom) = entry_with(lenient_policy);
    let custom_horizon = TimeTicks::default() + TimeDelta::from_days(3);
    custom.set_custom_release_time(custom_horizon);
    custom.inform_of_request(false);
    assert_eq!(custom_horizon, custom.get_release_time());
}

#[test]
fn overflow_protection() {
    let mut large_multiply_policy = BASE_POLICY;
    large_multiply_policy.multiply_factor = 256.0;
    let (now_ticks, mut custom) = entry_with(large_multiply_policy);

    for _ in 0..129 {
        now_ticks.set_now(now_ticks.now_ticks() + custom.get_time_until_release());
        custom.inform_of_request(false);
        assert!(custom.should_reject_request());
    }

    assert_eq!(20000, custom.get_time_until_release().in_milliseconds());
}
