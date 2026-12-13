//! quiche/http2/test_tools/hpack_example_test.cc at 0b2bc13f, case for case. EXPECT_QUICHE_DEATH is a panic
//! caught and its message matched.

use super::hpack_example::hpack_example_to_string_or_die;
use super::quiche_test::expect_debug_death;

#[test]
fn good_input() {
    let bytes = hpack_example_to_string_or_die(
        br#"
      40                                      | == Literal never indexed ==
                                              | Blank lines are OK in example:

      08                                      |   Literal name (len = 8)
      7061 7373 776f 7264                     | password
      06                                      |   Literal value (len = 6)
      7365 6372 6574                          | secret
                                              | -> password: secret
      "#,
    );
    let expected = [
        0x40, // Never Indexed, Literal Name and Value
        0x08, // Name Len: 8
        0x70, 0x61, 0x73, 0x73, 0x77, 0x6f, 0x72, 0x64, // Name: password
        0x06, // Value Len: 6
        0x73, 0x65, 0x63, 0x72, 0x65, 0x74, // Value: secret
    ];
    assert_eq!(&expected[..], &bytes[..]);
}

#[test]
fn invalid_input() {
    expect_debug_death(|| hpack_example_to_string_or_die(b"4"), "Truncated");
    expect_debug_death(|| hpack_example_to_string_or_die(b"4x"), "half");
    expect_debug_death(|| hpack_example_to_string_or_die(b""), "empty");
}
