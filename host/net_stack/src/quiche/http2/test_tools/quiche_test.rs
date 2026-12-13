//! The parts of quiche/common/platform/api/quiche_test.h the ported tests use: EXPECT_QUICHE_DEBUG_DEATH, as a
//! debug_assert's panic caught and its message matched against the C++ regular expression, whose only
//! metacharacters in these tests are `.*`.

use std::panic::{UnwindSafe, catch_unwind};

/// Whether `s` contains the pieces of `pattern` between its `.*`s, in order.
pub fn matches_dot_star(s: &str, pattern: &str) -> bool {
    let mut rest = s;
    for piece in pattern.split(".*") {
        match rest.find(piece) {
            Some(at) => rest = &rest[at + piece.len()..],
            None => return false,
        }
    }
    true
}

pub fn expect_debug_death<R>(f: impl FnOnce() -> R + UnwindSafe, pattern: &str) {
    let payload = catch_unwind(f)
        .err()
        .unwrap_or_else(|| panic!("no debug assertion fired; wanted {pattern:?}"));
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    assert!(
        matches_dot_star(&message, pattern),
        "{message:?} does not match {pattern:?}"
    );
}
