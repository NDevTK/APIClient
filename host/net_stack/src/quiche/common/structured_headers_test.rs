//! quiche/common/structured_headers_test.cc at ac027f30: the serialization and model cases, case for case, over
//! the test tables' rows that have an expected value. The parse cases need the parser, which is not ported: no
//! code here parses a structured field. C++'s const and non-const overloads of one accessor are one method here.

use super::structured_headers::*;

fn token(value: &str) -> Item {
    Item::token(value)
}

fn integer(value: i64) -> Item {
    Item::Integer(value)
}

fn boolean_param(key: &str, value: bool) -> (Vec<u8>, Item) {
    (key.into(), Item::Boolean(value))
}

fn double_param(key: &str, value: f64) -> (Vec<u8>, Item) {
    (key.into(), Item::Decimal(value))
}

fn param(key: &str, value: i64) -> (Vec<u8>, Item) {
    (key.into(), Item::Integer(value))
}

fn string_param(key: &str, value: &str) -> (Vec<u8>, Item) {
    (key.into(), Item::string(value))
}

fn byte_sequence_param(key: &str, value: &str) -> (Vec<u8>, Item) {
    (key.into(), Item::byte_sequence(value))
}

fn token_param(key: &str, value: &str) -> (Vec<u8>, Item) {
    (key.into(), token(value))
}

fn pi(item: Item, params: Parameters) -> ParameterizedItem {
    ParameterizedItem::new(item, params)
}

fn member(item: Item, params: Parameters) -> ParameterizedMember {
    ParameterizedMember::item(item, params)
}

fn inner(items: Vec<ParameterizedItem>, params: Parameters) -> ParameterizedMember {
    ParameterizedMember::inner_list(items, params)
}

fn dictionary(members: Vec<(&str, ParameterizedMember)>) -> Dictionary {
    Dictionary::new(members.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

/// item_test_cases' rows with an expected value: (name, raw, expected, canonical).
fn item_test_cases() -> Vec<(&'static str, &'static str, Item, Option<&'static str>)> {
    vec![
        ("leading whitespace", " foo", token("foo"), Some("foo")),
        ("trailing whitespace", "foo ", token("foo"), Some("foo")),
        ("leading asterisk", "*foo", token("*foo"), None),
        (
            "long integer",
            "999999999999999",
            integer(999999999999999),
            None,
        ),
        (
            "long negative integer",
            "-999999999999999",
            integer(-999999999999999),
            None,
        ),
        ("integral decimal", "1.0", Item::Decimal(1.0), None),
        ("trailing decimal", "1.", Item::Decimal(1.0), Some("1.0")),
        ("basic string", "\"foo\"", Item::string("foo"), None),
        (
            "valid quoting containing \\n",
            "\"\\\\n\"",
            Item::string("\\n"),
            None,
        ),
        (
            "valid quoting containing \\t",
            "\"\\\\t\"",
            Item::string("\\t"),
            None,
        ),
        (
            "valid quoting containing \\x",
            "\"\\\\x61\"",
            Item::string("\\x61"),
            None,
        ),
        (
            "valid quoting containing \\u",
            "\"\\\\u0061\"",
            Item::string("\\u0061"),
            None,
        ),
        (
            "bad padding dot",
            ":YQ=.:",
            Item::byte_sequence("a"),
            Some(":YQ==:"),
        ),
        (
            "all whitespace",
            ":    :",
            Item::byte_sequence(""),
            Some("::"),
        ),
    ]
}

/// parameterized_item_test_cases' rows with an expected value.
fn parameterized_item_test_cases() -> Vec<(
    &'static str,
    &'static str,
    ParameterizedItem,
    Option<&'static str>,
)> {
    vec![
        (
            "single parameter item",
            "text/html;q=1.0",
            pi(token("text/html"), vec![double_param("q", 1.0)]),
            None,
        ),
        (
            "missing parameter value item",
            "text/html;a;q=1.0",
            pi(
                token("text/html"),
                vec![boolean_param("a", true), double_param("q", 1.0)],
            ),
            None,
        ),
        (
            "missing terminal parameter value item",
            "text/html;q=1.0;a",
            pi(
                token("text/html"),
                vec![double_param("q", 1.0), boolean_param("a", true)],
            ),
            None,
        ),
        (
            "duplicate parameter keys with different value",
            "text/html;a=1;b=2;a=3.0",
            pi(
                token("text/html"),
                vec![double_param("a", 3.0), param("b", 2)],
            ),
            Some("text/html;a=3.0;b=2"),
        ),
        (
            "multiple duplicate parameter keys at different position",
            "text/html;c=1;a=2;b;b=3.0;a",
            pi(
                token("text/html"),
                vec![
                    param("c", 1),
                    boolean_param("a", true),
                    double_param("b", 3.0),
                ],
            ),
            Some("text/html;c=1;a;b=3.0"),
        ),
        (
            "duplicate parameter keys with missing value",
            "text/html;a;a=1",
            pi(token("text/html"), vec![param("a", 1)]),
            Some("text/html;a=1"),
        ),
        (
            "whitespace after ; parameterised item",
            "text/plain; q=0.5",
            pi(token("text/plain"), vec![double_param("q", 0.5)]),
            Some("text/plain;q=0.5"),
        ),
        (
            "extra whitespace parameterised item",
            "text/plain;  q=0.5;  charset=utf-8",
            pi(
                token("text/plain"),
                vec![double_param("q", 0.5), token_param("charset", "utf-8")],
            ),
            Some("text/plain;q=0.5;charset=utf-8"),
        ),
    ]
}

/// list_test_cases' rows with an expected value.
fn list_test_cases() -> Vec<(&'static str, &'static str, List, Option<&'static str>)> {
    vec![
        (
            "extra whitespace list of lists",
            "(1  42)",
            vec![inner(
                vec![pi(integer(1), vec![]), pi(integer(42), vec![])],
                vec![],
            )],
            Some("(1 42)"),
        ),
        (
            "basic parameterised list",
            "abc_123;a=1;b=2; cdef_456, ghi;q=\"9\";r=\"+w\"",
            vec![
                member(
                    token("abc_123"),
                    vec![
                        param("a", 1),
                        param("b", 2),
                        boolean_param("cdef_456", true),
                    ],
                ),
                member(
                    token("ghi"),
                    vec![string_param("q", "9"), string_param("r", "+w")],
                ),
            ],
            Some("abc_123;a=1;b=2;cdef_456, ghi;q=\"9\";r=\"+w\""),
        ),
        (
            "parameterised basic list of lists",
            "(1;a=1.0 2), (42 43)",
            vec![
                inner(
                    vec![
                        pi(integer(1), vec![double_param("a", 1.0)]),
                        pi(integer(2), vec![]),
                    ],
                    vec![],
                ),
                inner(
                    vec![pi(integer(42), vec![]), pi(integer(43), vec![])],
                    vec![],
                ),
            ],
            None,
        ),
        (
            "parameters on inner members",
            "(1;a=1.0 2;b=c), (42;d=?0 43;e=:Zmdo:)",
            vec![
                inner(
                    vec![
                        pi(integer(1), vec![double_param("a", 1.0)]),
                        pi(integer(2), vec![token_param("b", "c")]),
                    ],
                    vec![],
                ),
                inner(
                    vec![
                        pi(integer(42), vec![boolean_param("d", false)]),
                        pi(integer(43), vec![byte_sequence_param("e", "fgh")]),
                    ],
                    vec![],
                ),
            ],
            None,
        ),
        (
            "parameters on inner lists",
            "(1 2);a=1.0, (42 43);b=?0",
            vec![
                inner(
                    vec![pi(integer(1), vec![]), pi(integer(2), vec![])],
                    vec![double_param("a", 1.0)],
                ),
                inner(
                    vec![pi(integer(42), vec![]), pi(integer(43), vec![])],
                    vec![boolean_param("b", false)],
                ),
            ],
            None,
        ),
        (
            "default true values for parameters on inner list members",
            "(1;a 2), (42 43;b)",
            vec![
                inner(
                    vec![
                        pi(integer(1), vec![boolean_param("a", true)]),
                        pi(integer(2), vec![]),
                    ],
                    vec![],
                ),
                inner(
                    vec![
                        pi(integer(42), vec![]),
                        pi(integer(43), vec![boolean_param("b", true)]),
                    ],
                    vec![],
                ),
            ],
            None,
        ),
        (
            "default true values for parameters on inner lists",
            "(1 2);a, (42 43);b",
            vec![
                inner(
                    vec![pi(integer(1), vec![]), pi(integer(2), vec![])],
                    vec![boolean_param("a", true)],
                ),
                inner(
                    vec![pi(integer(42), vec![]), pi(integer(43), vec![])],
                    vec![boolean_param("b", true)],
                ),
            ],
            None,
        ),
        (
            "extra whitespace between parameters on inner list member",
            "(a;b; c b)",
            vec![inner(
                vec![
                    pi(
                        token("a"),
                        vec![boolean_param("b", true), boolean_param("c", true)],
                    ),
                    pi(token("b"), vec![]),
                ],
                vec![],
            )],
            Some("(a;b;c b)"),
        ),
        (
            "extra whitespace between parameters on inner list",
            "(a b);c; d, (e)",
            vec![
                inner(
                    vec![pi(token("a"), vec![]), pi(token("b"), vec![])],
                    vec![boolean_param("c", true), boolean_param("d", true)],
                ),
                inner(vec![pi(token("e"), vec![])], vec![]),
            ],
            Some("(a b);c;d, (e)"),
        ),
    ]
}

/// dictionary_test_cases' rows with an expected value.
fn dictionary_test_cases() -> Vec<(&'static str, &'static str, Dictionary, Option<&'static str>)> {
    vec![
        (
            "basic dictionary",
            "en=\"Applepie\", da=:aGVsbG8=:",
            dictionary(vec![
                ("en", member(Item::string("Applepie"), vec![])),
                ("da", member(Item::byte_sequence("hello"), vec![])),
            ]),
            None,
        ),
        (
            "tab separated dictionary",
            "a=1\t,\tb=2",
            dictionary(vec![
                ("a", member(integer(1), vec![])),
                ("b", member(integer(2), vec![])),
            ]),
            Some("a=1, b=2"),
        ),
        (
            "missing value with params dictionary",
            "a=1, b;foo=9, c=3",
            dictionary(vec![
                ("a", member(integer(1), vec![])),
                ("b", member(Item::Boolean(true), vec![param("foo", 9)])),
                ("c", member(integer(3), vec![])),
            ]),
            None,
        ),
        (
            "parameterised inner list member dict",
            "a=(\"1\";b=1;c=?0 \"2\");d=\"e\"",
            dictionary(vec![(
                "a",
                inner(
                    vec![
                        pi(
                            Item::string("1"),
                            vec![param("b", 1), boolean_param("c", false)],
                        ),
                        pi(Item::string("2"), vec![]),
                    ],
                    vec![string_param("d", "e")],
                ),
            )]),
            None,
        ),
        (
            "explicit true value with parameter",
            "a=?1;b=1",
            dictionary(vec![(
                "a",
                member(Item::Boolean(true), vec![param("b", 1)]),
            )]),
            Some("a;b=1"),
        ),
        (
            "implicit true value with parameter",
            "a;b=1",
            dictionary(vec![(
                "a",
                member(Item::Boolean(true), vec![param("b", 1)]),
            )]),
            None,
        ),
        (
            "implicit true value with implicitly-valued parameter",
            "a;b",
            dictionary(vec![(
                "a",
                member(Item::Boolean(true), vec![boolean_param("b", true)]),
            )]),
            None,
        ),
    ]
}

#[test]
fn serialize_item_test() {
    for (name, raw, expected, canonical) in item_test_cases() {
        assert_eq!(
            Some(canonical.unwrap_or(raw)),
            serialize_bare_item(&expected).as_deref(),
            "{name}"
        );
    }
}

#[test]
fn serialize_parameterized_item() {
    for (name, raw, expected, canonical) in parameterized_item_test_cases() {
        assert_eq!(
            Some(canonical.unwrap_or(raw)),
            serialize_item(&expected).as_deref(),
            "{name}"
        );
    }
}

/// Items with no type are not serialized.
#[test]
fn unserializable_items() {
    assert_eq!(None, serialize_bare_item(&Item::default()));
}

#[test]
fn unserializable_tokens() {
    let bad_tokens: [(&str, &[u8]); 17] = [
        ("empty token", b""),
        ("contains high ascii", b"a\xff"),
        ("contains nonprintable character", b"a\x7f"),
        ("contains C0", b"a\x01"),
        ("UTF-8 encoded", b"a\xc3\xa9"),
        ("contains TAB", b"a\t"),
        ("contains LF", b"a\n"),
        ("contains CR", b"a\r"),
        ("contains SP", b"a "),
        ("begins with digit", b"9token"),
        ("begins with hyphen", b"-token"),
        ("begins with LF", b"\ntoken"),
        ("begins with SP", b" token"),
        ("begins with colon", b":token"),
        ("begins with percent", b"%token"),
        ("begins with period", b".token"),
        ("begins with slash", b"/token"),
    ];
    for (name, value) in bad_tokens {
        assert_eq!(None, serialize_bare_item(&Item::token(value)), "{name}");
    }
}

#[test]
fn unserializable_keys() {
    let bad_keys: [(&str, &[u8]); 18] = [
        ("empty key", b""),
        ("contains high ascii", b"a\xff"),
        ("contains nonprintable character", b"a\x7f"),
        ("contains C0", b"a\x01"),
        ("UTF-8 encoded", b"a\xc3\xa9"),
        ("contains TAB", b"a\t"),
        ("contains LF", b"a\n"),
        ("contains CR", b"a\r"),
        ("contains SP", b"a "),
        ("begins with uppercase", b"Atoken"),
        ("begins with digit", b"9token"),
        ("begins with hyphen", b"-token"),
        ("begins with LF", b"\ntoken"),
        ("begins with SP", b" token"),
        ("begins with colon", b":token"),
        ("begins with percent", b"%token"),
        ("begins with period", b".token"),
        ("begins with slash", b"/token"),
    ];
    for (name, value) in bad_keys {
        let item = pi(Item::string("a"), vec![(value.to_vec(), Item::string("a"))]);
        assert_eq!(None, serialize_item(&item), "{name}");
    }
}

#[test]
fn unserializable_strings() {
    let bad_strings: [(&str, &[u8]); 7] = [
        ("contains high ascii", b"a\xff"),
        ("contains nonprintable character", b"a\x7f"),
        ("UTF-8 encoded", b"a\xc3\xa9"),
        ("contains TAB", b"a\t"),
        ("contains LF", b"a\n"),
        ("contains CR", b"a\r"),
        ("contains C0", b"a\x01"),
    ];
    for (name, value) in bad_strings {
        assert_eq!(None, serialize_bare_item(&Item::string(value)), "{name}");
    }
}

#[test]
fn unserializable_integers() {
    assert_eq!(None, serialize_bare_item(&integer(1_000_000_000_000_000)));
    assert_eq!(None, serialize_bare_item(&integer(-1_000_000_000_000_000)));
}

#[test]
fn unserializable_decimals() {
    for value in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1e12,
        1e12 - 0.0001,
        1e12 - 0.0005,
        -1e12,
        -1e12 + 0.0001,
        -1e12 + 0.0005,
    ] {
        assert_eq!(None, serialize_bare_item(&Item::Decimal(value)), "{value}");
    }
}

/// nextafter(x, 0) for a positive finite x.
fn next_toward_zero(x: f64) -> f64 {
    f64::from_bits(x.to_bits() - 1)
}

/// Values no header parses to, but valid doubles, which serialize with rounding.
#[test]
fn serialize_unparseable_decimals() {
    let float_test_cases = [
        ("negative 0", -0.0, "0.0"),
        ("0.0001", 0.0001, "0.0"),
        ("0.0000001", 0.0000001, "0.0"),
        ("1.0001", 1.0001, "1.0"),
        ("1.0009", 1.0009, "1.001"),
        ("round positive odd decimal", 0.0015, "0.002"),
        ("round positive even decimal", 0.0025, "0.002"),
        ("round negative odd decimal", -0.0015, "-0.002"),
        ("round negative even decimal", -0.0025, "-0.002"),
        ("round decimal up to integer part", 9.9995, "10.0"),
        (
            "round tie to even, below the midpoint as a float",
            0.5015,
            "0.502",
        ),
        (
            "round negative tie to even, below the midpoint as a float",
            -0.5015,
            "-0.502",
        ),
        (
            "round tie to even, second below-midpoint witness",
            0.5035,
            "0.504",
        ),
        (
            "round tie to even, above the midpoint as a float",
            2.0005,
            "2.0",
        ),
        (
            "round negative tie to even, above the midpoint as a float",
            -2.0005,
            "-2.0",
        ),
        ("subnormal numbers", f64::from_bits(1), "0.0"),
        ("round up to 10 digits", 1e9 - 0.0000001, "1000000000.0"),
        ("round up to 11 digits", 1e10 - 0.000001, "10000000000.0"),
        ("round up to 12 digits", 1e11 - 0.00001, "100000000000.0"),
        (
            "largest serializable float",
            next_toward_zero(1e12 - 0.0005),
            "999999999999.999",
        ),
        (
            "largest serializable negative float",
            -next_toward_zero(1e12 - 0.0005),
            "-999999999999.999",
        ),
        // This fails if the fractional portion is truncated.
        ("float rounds up to next int", 3.9999999, "4.0"),
        // This fails if the value is rounded to more than 3 digits, and then to 3.
        ("don't double round", 3.99949, "3.999"),
        // This fails if the value is rounded to 3 digits, and then to the digits left.
        ("don't double round", 123456789.99949, "123456789.999"),
    ];
    for (name, value, canonical) in float_test_cases {
        assert_eq!(
            Some(canonical),
            serialize_bare_item(&Item::Decimal(value)).as_deref(),
            "{name}"
        );
    }
}

#[test]
fn serialize_list_test() {
    for (name, raw, expected, canonical) in list_test_cases() {
        assert_eq!(
            Some(canonical.unwrap_or(raw)),
            serialize_list(&expected).as_deref(),
            "{name}"
        );
    }
}

#[test]
fn unserializable_lists() {
    let bad_lists: Vec<(&str, List)> = vec![
        (
            "Default-constructed member",
            vec![ParameterizedMember::default()],
        ),
        (
            "Param value is null",
            vec![member(token("abc"), vec![(b"a".to_vec(), Item::Null)])],
        ),
        ("Null item as member", vec![member(Item::Null, vec![])]),
        (
            "Unserializable item as member",
            vec![member(token("\n"), vec![])],
        ),
        (
            "Key is empty",
            vec![member(token("abc"), vec![param("", 1)])],
        ),
        (
            "Key containswhitespace",
            vec![member(token("abc"), vec![param("a\n", 1)])],
        ),
        (
            "Key contains UTF8",
            vec![member(
                token("abc"),
                vec![(b"a\xc3\xa9".to_vec(), integer(1))],
            )],
        ),
        (
            "Key contains unprintable characters",
            vec![member(token("abc"), vec![param("a\x7f", 1)])],
        ),
        (
            "Key contains disallowed characters",
            vec![member(token("abc"), vec![param("a:", 1)])],
        ),
        (
            "Param value is unserializable",
            vec![member(token("abc"), vec![token_param("a", "\n")])],
        ),
        (
            "Inner list contains unserializable item",
            vec![inner(vec![pi(token("\n"), vec![])], vec![])],
        ),
    ];
    for (name, value) in bad_lists {
        assert_eq!(None, serialize_list(&value), "{name}");
    }
}

#[test]
fn serialize_dictionary_test() {
    for (name, raw, expected, canonical) in dictionary_test_cases() {
        assert_eq!(
            Some(canonical.unwrap_or(raw)),
            serialize_dictionary(&expected).as_deref(),
            "{name}"
        );
    }
}

#[test]
fn dictionary_constructors() {
    let key0: &[u8] = b"key0";
    let key1: &[u8] = b"key1";
    let member0 = member(Item::string("Applepie"), vec![]);
    let member1 = member(Item::byte_sequence("hello"), vec![]);

    let mut dict = Dictionary::default();
    assert!(dict.is_empty());
    assert_eq!(0, dict.len());
    *dict.get_or_insert(key0) = member0.clone();
    assert!(!dict.is_empty());
    assert_eq!(1, dict.len());

    let dict_copy = dict.clone();
    assert!(!dict_copy.is_empty());
    assert_eq!(1, dict_copy.len());
    assert_eq!(dict, dict_copy);

    let dict_init = Dictionary::new(vec![
        (key0.to_vec(), member0.clone()),
        (key1.to_vec(), member1.clone()),
    ]);
    assert!(!dict_init.is_empty());
    assert_eq!(2, dict_init.len());
    assert_eq!(&member0, dict_init.at_key(key0));
    assert_eq!(&member1, dict_init.at_key(key1));
}

#[test]
fn dictionary_clear() {
    let key0: &[u8] = b"key0";
    let member0 = member(Item::string("Applepie"), vec![]);

    let mut dict = Dictionary::new(vec![(key0.to_vec(), member0)]);
    assert_eq!(1, dict.len());
    assert!(!dict.is_empty());
    assert!(dict.contains(key0));

    dict.clear();
    assert_eq!(0, dict.len());
    assert!(dict.is_empty());
    assert!(!dict.contains(key0));
}

#[test]
fn dictionary_accessors() {
    let key0: &[u8] = b"key0";
    let key1: &[u8] = b"key1";

    let nonempty_member0 = member(Item::string("Applepie"), vec![]);
    let nonempty_member1 = member(Item::byte_sequence("hello"), vec![]);
    let empty_member = ParameterizedMember::default();

    let mut dict = Dictionary::new(vec![(key0.to_vec(), nonempty_member0.clone())]);
    assert!(dict.contains(key0));
    assert_eq!(&nonempty_member0, dict.get_or_insert(key0));
    assert!(std::ptr::eq(dict.at_key(key0), dict.at(0)));

    {
        let (key, value) = dict.find(key0).expect("key0 is present");
        assert_eq!(key0, &key[..]);
        assert_eq!(&nonempty_member0, value);
    }

    // A key not yet present gets an empty member from the key accessor.
    assert!(!dict.contains(key1));
    assert!(dict.find(key1).is_none());
    assert_eq!(&empty_member, dict.get_or_insert(key1));
    assert!(dict.contains(key1));
    assert!(std::ptr::eq(dict.at_key(key1), dict.at(1)));

    *dict.get_or_insert(key1) = nonempty_member1.clone();
    assert_eq!(&nonempty_member1, dict.at_key(key1));
    assert_eq!(&nonempty_member1, dict.at(1));
    *dict.at_mut(1) = empty_member.clone();
    assert_eq!(&empty_member, dict.at_key(key1));
}

#[test]
fn unserializable_dictionary() {
    let bad_dictionaries = [
        (
            "Default-constructed member",
            dictionary(vec![("abc", ParameterizedMember::default())]),
        ),
        (
            "Param value is null",
            dictionary(vec![(
                "abc",
                member(token("abc"), vec![(b"a".to_vec(), Item::Null)]),
            )]),
        ),
        (
            "Unserializable dict key",
            dictionary(vec![("ABC", member(token("abc"), vec![]))]),
        ),
        (
            "Dictionary item is unserializable",
            dictionary(vec![("abc", member(token("abc="), vec![]))]),
        ),
        (
            "Param value is unserializable",
            dictionary(vec![(
                "abc",
                member(token("abc"), vec![token_param("a", "\n")]),
            )]),
        ),
        (
            "Dictionary inner-list contains unserializable item",
            dictionary(vec![(
                "abc",
                inner(vec![pi(token("abc="), vec![])], vec![]),
            )]),
        ),
    ];
    for (name, value) in bad_dictionaries {
        assert_eq!(None, serialize_dictionary(&value), "{name}");
    }
}

#[test]
fn get_if_token() {
    let value = Item::token("abc");
    assert!(value.get_if_byte_sequence().is_none());
    assert!(value.get_if_string().is_none());
    assert_eq!(Some(&b"abc"[..]), value.get_if_token());
}

#[test]
fn get_if_byte_sequence() {
    let value = Item::byte_sequence("def");
    assert!(value.get_if_string().is_none());
    assert!(value.get_if_token().is_none());
    assert_eq!(Some(&b"def"[..]), value.get_if_byte_sequence());
}

#[test]
fn tag_based_constructors() {
    let with_null: &[u8] = b"a\0b";

    assert_eq!(Some(&b"hello"[..]), Item::string("hello").get_if_string());
    assert_eq!(
        Some(&b"foo"[..]),
        Item::string(String::from("foo")).get_if_string()
    );
    assert_eq!(Some(with_null), Item::string(with_null).get_if_string());

    assert_eq!(Some(&b"hello"[..]), Item::token("hello").get_if_token());
    assert_eq!(
        Some(&b"foo"[..]),
        Item::token(String::from("foo")).get_if_token()
    );
    assert_eq!(Some(with_null), Item::token(with_null).get_if_token());

    assert_eq!(
        Some(&b"hello"[..]),
        Item::byte_sequence("hello").get_if_byte_sequence()
    );
    assert_eq!(
        Some(&b"foo"[..]),
        Item::byte_sequence(String::from("foo")).get_if_byte_sequence()
    );
    assert_eq!(
        Some(with_null),
        Item::byte_sequence(with_null).get_if_byte_sequence()
    );
}

#[test]
fn parameterized_member_get_with_params() {
    {
        // The getters answer the default constructor's empty member.
        let member = ParameterizedMember::default();
        assert!(member.get_if_item().is_none());
        assert!(member.get_if_inner_list().is_none());
    }

    {
        let item = integer(123);
        let params: Parameters = vec![boolean_param("abc", true)];

        let member = member(item.clone(), params.clone());

        assert_eq!(Some(&pi(item, params)), member.get_if_item());
        assert!(member.get_if_inner_list().is_none());
    }

    {
        let items = vec![pi(integer(123), vec![boolean_param("abc", true)])];
        let params: Parameters = vec![token_param("def", "xyz")];

        let member = inner(items.clone(), params.clone());

        assert!(member.get_if_item().is_none());
        assert_eq!(
            Some(&InnerList::new(items, params)),
            member.get_if_inner_list()
        );
    }
}

/// The armed control: Boolean true as a dictionary member's value is written as the bare key, so the "=?1" form
/// fails the comparison.
#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_dictionary_true_value() {
    let dict = dictionary(vec![("a", member(Item::Boolean(true), vec![]))]);
    assert_eq!(Some("a=?1"), serialize_dictionary(&dict).as_deref());
}
