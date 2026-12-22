//! base/json/json_reader_unittest.cc at 159.0.8154.112, case for case under Chrome's names. StringOptimizations
//! moves values out of a parsed tree, which Rust's ownership makes a plain move; it is kept as the reads it
//! asserts. CanParseAnythingWithoutCrashing is the json_reader fuzz target.

use super::json_reader::*;
use crate::base::values::{DictValue, Value};

/// U+FFFD REPLACEMENT CHARACTER.
const U_FFFD: &str = "\u{FFFD}";

fn read(json: &str, options: JsonParserOptions) -> Option<Value> {
    super::json_reader::read(json.as_bytes(), options, ABSOLUTE_MAX_DEPTH)
}

fn read_bytes(json: &[u8], options: JsonParserOptions) -> Option<Value> {
    super::json_reader::read(json, options, ABSOLUTE_MAX_DEPTH)
}

fn read_with_error(json: &str, options: JsonParserOptions) -> Result<Value, JsonReaderError> {
    read_and_return_value_with_error(json.as_bytes(), options)
}

/// DictValue::FindByDottedPath.
fn find_by_dotted_path<'a>(dict: &'a DictValue, path: &str) -> Option<&'a Value> {
    let mut current_dict = dict;
    let mut components = path.split('.').peekable();
    loop {
        let current_value = current_dict.find(components.next().expect("a path has a component"));
        if components.peek().is_none() {
            return current_value;
        }
        current_dict = current_value?.get_if_dict()?;
    }
}

const EXT: JsonParserOptions = JSON_PARSE_CHROMIUM_EXTENSIONS;

#[test]
fn whitespace() {
    assert!(read("   null   ", EXT).unwrap().is_none());
}

#[test]
fn invalid_string() {
    assert!(read("", EXT).is_none());
    assert!(read("nu", EXT).is_none());
}

#[test]
fn simple_bool() {
    assert!(read("true  ", EXT).unwrap().is_bool());
}

#[test]
fn embedded_comments() {
    assert!(read("/* comment */null", EXT).unwrap().is_none());
    assert!(read("40 /* comment */", EXT).unwrap().is_int());
    assert!(read("true // comment", EXT).unwrap().is_bool());
    assert!(
        read("{   \"cheese\": 3\n\n   // Here's a comment\n}", EXT)
            .unwrap()
            .is_dict()
    );
    assert!(
        read("{   \"cheese\": 3// Here's a comment\n}", EXT)
            .unwrap()
            .is_dict()
    );
    assert!(
        read(
            "{   \"cheese\": 3// Here's a comment // and another\n}",
            EXT
        )
        .unwrap()
        .is_dict()
    );
    assert_eq!(
        read("/* comment */\"sample string\"", EXT)
            .unwrap()
            .get_string(),
        "sample string"
    );
    let root = read("[1, /* comment, 2 ] */ \n 3]", EXT).unwrap();
    let list = root.get_if_list().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].get_int(), 1);
    assert_eq!(list[1].get_int(), 3);
    assert_eq!(read("[1, /*a*/2, 3]", EXT).unwrap().get_list().len(), 3);
    assert_eq!(read("/* comment **/42", EXT).unwrap().get_int(), 42);
    assert_eq!(
        read("/* comment **/\n// */ 43\n44", EXT).unwrap().get_int(),
        44
    );
    // At one point, this parsed successfully as the value three.
    assert!(read("/33", EXT).is_none());
}

#[test]
fn ints() {
    assert_eq!(read("43", EXT).unwrap().get_int(), 43);
}

#[test]
fn non_decimal_numbers() {
    // According to RFC 8259, oct, hex, and leading zeros are invalid JSON.
    assert!(read("043", EXT).is_none());
    assert!(read("0x43", EXT).is_none());
    assert!(read("00", EXT).is_none());
}

#[test]
fn number_zero() {
    let root = read("0", EXT).unwrap();
    assert!(root.is_int());
    assert_eq!(root.get_int(), 0);
}

#[test]
fn large_int_promotion() {
    let root = read("2147483648", EXT).unwrap();
    assert!(root.is_double());
    assert_eq!(root.get_double(), 2147483648.0);
    let root = read("-2147483649", EXT).unwrap();
    assert!(root.is_double());
    assert_eq!(root.get_double(), -2147483649.0);
}

#[test]
fn larger_int_is_lossy() {
    let root = read("9223372036854775807", EXT).unwrap();
    assert!(!root.is_int());
    assert!(root.is_double());
    assert_eq!(
        format!("{:.6}", root.get_double()),
        "9223372036854775808.000000"
    );
}

#[test]
fn doubles() {
    for (input, expected) in [
        ("43.1", 43.1),
        ("4.3e-1", 0.43),
        ("2.1e0", 2.1),
        ("2.1e+0001", 21.0),
        ("0.01", 0.01),
        ("1.00", 1.0),
        // Some "parse to float64" implementations find this one tricky.
        ("122.416294033786585", 122.416_294_033_786_59),
    ] {
        let root = read(input, EXT).unwrap();
        assert!(root.is_double(), "{input}");
        assert_eq!(root.get_double(), expected, "{input}");
    }
    // This is syntactically valid, but out of range of a double.
    assert!(read_with_error("1e1000", JSON_PARSE_RFC).is_err());
}

#[test]
fn fractional_numbers() {
    // Fractional parts must have a digit before and after the decimal point.
    assert!(read("1.", EXT).is_none());
    assert!(read(".1", EXT).is_none());
    assert!(read("1.e10", EXT).is_none());
}

#[test]
fn exponential_numbers() {
    // Exponent must have a digit following the 'e'.
    assert!(read("1e", EXT).is_none());
    assert!(read("1E", EXT).is_none());
    assert!(read("1e1.", EXT).is_none());
    assert!(read("1e1.0", EXT).is_none());
}

#[test]
fn invalid_inf_nan() {
    // The largest finite double is roughly 1.8e308.
    assert!(read("1e1000", EXT).is_none());
    assert!(read("-1e1000", EXT).is_none());
    assert!(read("NaN", EXT).is_none());
    assert!(read("nan", EXT).is_none());
    assert!(read("inf", EXT).is_none());
}

#[test]
fn invalid_numbers() {
    assert!(read("4.3", EXT).is_some());
    assert!(read("4.", EXT).is_none());
    assert!(read("4.3.1", EXT).is_none());
    assert!(read("4e3.1", EXT).is_none());
    assert!(read("4.a", EXT).is_none());
    assert!(read("42a", EXT).is_none());
}

#[test]
fn zeroes() {
    let root = read("0", EXT).unwrap();
    assert!(root.is_int());
    assert_eq!(root.get_int(), 0);

    let root = read("0.0", EXT).unwrap();
    assert!(root.is_double());
    assert_eq!(root.get_double(), 0.0);
    assert!(!root.get_double().is_sign_negative());

    let root = read("-0", EXT).unwrap();
    assert!(root.is_double());
    assert_eq!(root.get_double(), 0.0);
    assert!(root.get_double().is_sign_negative());

    let root = read("-0.0", EXT).unwrap();
    assert!(root.is_double());
    assert_eq!(root.get_double(), -0.0);
    assert!(root.get_double().is_sign_negative());
}

#[test]
fn simple_string() {
    assert_eq!(
        read("\"hello world\"", EXT).unwrap().get_string(),
        "hello world"
    );
}

#[test]
fn empty_string() {
    assert_eq!(read("\"\"", EXT).unwrap().get_string(), "");
}

#[test]
fn basic_string_escapes() {
    let root = read("\" \\\"\\\\\\/\\b\\f\\n\\r\\t\"", EXT).unwrap();
    assert_eq!(root.get_string(), " \"\\/\u{8}\u{c}\n\r\t");
}

#[test]
fn unicode_escapes() {
    // Test hex and unicode escapes including the null character.
    let root = read("\"\\x41\\xFF\\x00\\u1234\\u0000\"", EXT).unwrap();
    assert_eq!(root.get_string(), "A\u{FF}\0\u{1234}\0");
    // The contents of a Unicode escape may only be four hex chars.
    assert!(read("\"\\u0x12\"", EXT).is_none());
    // Surrogate pairs are allowed in JSON.
    assert!(read("\"\\uD834\\uDD1E\"", EXT).is_some());
}

#[test]
fn invalid_strings() {
    assert!(read("\"no closing quote", EXT).is_none());
    assert!(read("\"\\z invalid escape char\"", EXT).is_none());
    assert!(read("\"\\xAQ invalid hex code\"", EXT).is_none());
    assert!(read("not enough hex chars\\x1\"", EXT).is_none());
    assert!(read("\"not enough escape chars\\u123\"", EXT).is_none());
    assert!(read("\"extra backslash at end of input\\\"", EXT).is_none());
}

#[test]
fn basic_array() {
    let root = read("[true, false, null]", EXT).unwrap();
    assert_eq!(root.get_list().len(), 3);
    // Test with trailing comma. Should be parsed the same as above.
    let root2 = read("[true, false, null, ]", JSON_ALLOW_TRAILING_COMMAS).unwrap();
    assert_eq!(root, root2);
}

#[test]
fn empty_array() {
    assert!(read("[]", EXT).unwrap().get_list().is_empty());
}

#[test]
fn complete_array() {
    assert_eq!(
        read("[\"a\", 3, 4.56, null]", EXT)
            .unwrap()
            .get_list()
            .len(),
        4
    );
}

#[test]
fn nested_arrays() {
    let value = read(
        "[[true], [], {\"smell\": \"nice\",\"taste\": \"yummy\" }, [false, [], [null]], null]",
        EXT,
    )
    .unwrap();
    assert_eq!(value.get_list().len(), 5);
    // Lots of trailing commas.
    let root2 = read(
        "[[true], [], {\"smell\": \"nice\",\"taste\": \"yummy\" }, [false, [], [null, ]  , ], null,]",
        JSON_ALLOW_TRAILING_COMMAS,
    )
    .unwrap();
    assert_eq!(value, root2);
}

#[test]
fn invalid_arrays() {
    // Missing close brace.
    assert!(read("[[true], [], [false, [], [null]], null", EXT).is_none());
    // Too many commas.
    assert!(read("[true,, null]", EXT).is_none());
    assert!(read("[true,, null]", JSON_ALLOW_TRAILING_COMMAS).is_none());
    // No commas.
    assert!(read("[true null]", EXT).is_none());
    // Trailing comma.
    assert!(read("[true,]", EXT).is_none());
}

#[test]
fn array_trailing_comma() {
    let value = read("[true,]", JSON_ALLOW_TRAILING_COMMAS).unwrap();
    let list = value.get_list();
    assert_eq!(list.len(), 1);
    assert!(list[0].get_bool());
}

#[test]
fn array_trailing_comma_no_empty_elements() {
    assert!(read("[,]", JSON_ALLOW_TRAILING_COMMAS).is_none());
    assert!(read("[true,,]", JSON_ALLOW_TRAILING_COMMAS).is_none());
    assert!(read("[,true,]", JSON_ALLOW_TRAILING_COMMAS).is_none());
    assert!(read("[true,,false]", JSON_ALLOW_TRAILING_COMMAS).is_none());
}

#[test]
fn empty_dictionary() {
    assert!(read("{}", EXT).unwrap().is_dict());
}

#[test]
fn complete_dictionary() {
    let root1 = read(
        "{\"number\":9.87654321, \"null\":null , \"\\x53\" : \"str\", \"bool\": false, \"more\": {} }",
        EXT,
    )
    .unwrap();
    let root1_dict = root1.get_dict();
    assert_eq!(root1_dict.find_double("number"), Some(9.87654321));
    assert!(root1_dict.find("null").unwrap().is_none());
    assert_eq!(root1_dict.find_string("S"), Some("str"));
    assert_eq!(root1_dict.find_bool("bool"), Some(false));

    let ext_commas = EXT | JSON_ALLOW_TRAILING_COMMAS;
    for input in [
        "{\"number\":9.87654321, \"null\":null , \"\\x53\" : \"str\", \"bool\": false, \"more\": {},}",
        // Test newline equivalence.
        "{\n  \"number\":9.87654321,\n  \"null\":null,\n  \"\\x53\":\"str\",\n  \"bool\": false,\n  \
         \"more\": {},\n}\n",
        "{\r\n  \"number\":9.87654321,\r\n  \"null\":null,\r\n  \"\\x53\":\"str\",\r\n  \"bool\": false,\r\n  \
         \"more\": {},\r\n}\r\n",
    ] {
        assert_eq!(
            read(input, ext_commas).unwrap().get_dict(),
            root1_dict,
            "{input:?}"
        );
    }
}

#[test]
fn nested_dictionaries() {
    let root1 = read(
        "{\"inner\":{\"array\":[true, 3, 4.56, null]},\"false\":false,\"d\":{}}",
        EXT,
    )
    .unwrap();
    let root1_dict = root1.get_dict();
    let inner_dict = root1_dict.find_dict("inner").unwrap();
    assert_eq!(inner_dict.find_list("array").unwrap().len(), 4);
    assert_eq!(root1_dict.find_bool("false"), Some(false));
    assert!(root1_dict.find_dict("d").is_some());

    let root2 = read(
        "{\"inner\": {\"array\":[true, 3, 4.56, null] , },\"false\":false,\"d\":{},}",
        JSON_ALLOW_TRAILING_COMMAS,
    )
    .unwrap();
    assert_eq!(root1, root2);
}

#[test]
fn dictionary_keys_with_periods() {
    let root = read("{\"a.b\":3,\"c\":2,\"d.e.f\":{\"g.h.i.j\":1}}", EXT).unwrap();
    let root_dict = root.get_dict();
    assert_eq!(root_dict.find_int("a.b"), Some(3));
    assert_eq!(root_dict.find_int("c"), Some(2));
    let inner_dict = root_dict.find_dict("d.e.f").unwrap();
    assert_eq!(inner_dict.size(), 1);
    assert_eq!(inner_dict.find_int("g.h.i.j"), Some(1));

    let root = read("{\"a\":{\"b\":2},\"a.b\":1}", EXT).unwrap();
    let root_dict = root.get_dict();
    assert_eq!(find_by_dotted_path(root_dict, "a.b").unwrap().get_int(), 2);
    assert_eq!(root_dict.find_int("a.b"), Some(1));
}

#[test]
fn duplicate_keys() {
    let root = read("{\"x\":1,\"x\":2,\"y\":3}", EXT).unwrap();
    assert_eq!(root.get_dict().find_int("x"), Some(2));
}

#[test]
fn invalid_dictionaries() {
    // No closing brace.
    assert!(read("{\"a\": true", EXT).is_none());
    // Keys must be quoted strings.
    assert!(read("{foo:true}", EXT).is_none());
    assert!(read("{1234: false}", EXT).is_none());
    assert!(read("{:false}", EXT).is_none());
    assert!(read("{ , }", EXT).is_none());
    // Trailing comma.
    assert!(read("{\"a\":true,}", EXT).is_none());
    // Too many commas.
    assert!(read("{\"a\":true,,\"b\":false}", EXT).is_none());
    assert!(read("{\"a\":true,,\"b\":false}", JSON_ALLOW_TRAILING_COMMAS).is_none());
    // No separator.
    assert!(read("{\"a\" \"b\"}", EXT).is_none());
    // Lone comma.
    assert!(read("{,}", EXT).is_none());
    assert!(read("{,}", JSON_ALLOW_TRAILING_COMMAS).is_none());
    assert!(read("{\"a\":true,,}", JSON_ALLOW_TRAILING_COMMAS).is_none());
    assert!(read("{,\"a\":true}", JSON_ALLOW_TRAILING_COMMAS).is_none());
    assert!(read("{\"a\":true,,\"b\":false}", JSON_ALLOW_TRAILING_COMMAS).is_none());
}

#[test]
fn stack_overflow() {
    let evil = "[".repeat(1_000_000) + &"]".repeat(1_000_000);
    assert!(read(&evil, EXT).is_none());
    // A few thousand adjacent lists is fine.
    let not_evil = "[".to_owned() + &"[],".repeat(5000) + "[]]";
    assert_eq!(read(&not_evil, EXT).unwrap().get_list().len(), 5001);
}

#[test]
fn utf8_input() {
    let root = read("\"\u{7f51}\u{9875}\"", EXT).unwrap();
    assert_eq!(root.get_string(), "\u{7f51}\u{9875}");

    let root = read_bytes(b"{\"path\": \"/tmp/\xc3\xa0\xc3\xa8\xc3\xb2.png\"}", EXT).unwrap();
    assert_eq!(
        root.get_dict().find_string("path"),
        Some("/tmp/\u{e0}\u{e8}\u{f2}.png")
    );

    // JSON can encode non-characters.
    let mut noncharacters: Vec<char> =
        vec!['\u{FDD0}', '\u{FDDF}', '\u{FDEF}', '\u{FFFE}', '\u{FFFF}'];
    for plane in 1..=0x10u32 {
        for low in [0xFFFE, 0xFFFF] {
            noncharacters.push(char::from_u32(plane << 16 | low).unwrap());
        }
    }
    assert_eq!(noncharacters.len(), 37);
    for noncharacter in noncharacters {
        let root = read(&format!("\"{noncharacter}\""), EXT).unwrap();
        assert_eq!(root.get_string(), noncharacter.to_string());
    }
}

#[test]
fn invalid_utf8_input() {
    assert!(read_bytes(b"\"345\xb0\xa1\xb0\xa2\"", EXT).is_none());
    assert!(read_bytes(b"\"123\xc0\x81\"", EXT).is_none());
    assert!(read_bytes(b"\"abc\xc0\xae\"", EXT).is_none());
}

#[test]
fn utf16_escapes() {
    assert_eq!(
        read("\"\\u20ac3,14\"", EXT).unwrap().get_string(),
        "\u{20ac}3,14"
    );
    let root = read("\"\\ud83d\\udca9\\ud83d\\udc6c\"", EXT).unwrap();
    assert_eq!(root.get_string(), "\u{1f4a9}\u{1f46c}");
}

#[test]
fn invalid_utf16_escapes() {
    for case in [
        "\"\\u123\"",         // Invalid scalar.
        "\"\\ud83d\"",        // Invalid scalar.
        "\"\\u$%@!\"",        // Invalid scalar.
        "\"\\uzz89\"",        // Invalid scalar.
        "\"\\ud83d\\udca\"",  // Invalid lower surrogate.
        "\"\\ud83d\\ud83d\"", // Invalid lower surrogate.
        "\"\\ud83d\\uaaaZ\"", // Invalid lower surrogate.
        "\"\\ud83foo\"",      // No lower surrogate.
        "\"\\ud83d\\foo\"",   // No lower surrogate.
        "\"\\ud83\\foo\"",    // Invalid upper surrogate.
        "\"\\ud83d\\u1\"",    // No lower surrogate.
        "\"\\ud83\\u1\"",     // Invalid upper surrogate.
    ] {
        assert!(read(case, EXT).is_none(), "{case}");
    }
}

#[test]
fn literal_roots() {
    assert!(read("null", EXT).unwrap().is_none());
    assert!(read("true", EXT).unwrap().get_bool());
    assert_eq!(read("10", EXT).unwrap().get_int(), 10);
    assert_eq!(read("\"root\"", EXT).unwrap().get_string(), "root");
}

#[test]
fn read_from_file() {
    let input = include_bytes!("testdata/bom_feff.json");
    let value = read_and_return_value_with_error(input, EXT).unwrap();
    assert!(value.is_dict());
}

#[test]
fn string_optimizations() {
    let root = read(
        "{  \"test\": {    \"foo\": true,    \"bar\": 3.14,    \"baz\": \"bat\",    \"moo\": \"cow\"  },  \
         \"list\": [    \"a\",    \"b\"  ]}",
        JSON_PARSE_RFC,
    )
    .unwrap();
    let root_dict = root.take_dict();
    let dict = root_dict.find_dict("test").unwrap().clone();
    let list = root_dict.find_list("list").unwrap().clone();
    drop(root_dict);
    assert!(dict.find("foo").unwrap().get_bool());
    // The document's literal, not an approximation of pi.
    #[allow(clippy::approx_constant)]
    let bar = 3.14;
    assert_eq!(dict.find("bar").unwrap().get_double(), bar);
    assert_eq!(dict.find("baz").unwrap().get_string(), "bat");
    assert_eq!(dict.find("moo").unwrap().get_string(), "cow");
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].get_string(), "a");
    assert_eq!(list[1].get_string(), "b");
}

#[test]
fn invalid_sanity() {
    for input in [
        "/* test *",
        "{\"foo\"",
        "{\"foo\":",
        "  [",
        "\"\\u123g\"",
        "{\n\"eh:\n}",
    ] {
        let root = read_with_error(input, EXT);
        assert!(!root.unwrap_err().message.is_empty(), "{input:?}");
    }
}

#[test]
fn illegal_trailing_null() {
    let root = read_and_return_value_with_error(b"\"null\"\0", EXT);
    assert!(!root.unwrap_err().message.is_empty());
}

#[test]
fn ascii_control_codes() {
    // A literal \r or \n in a string is accepted with the Chromium extensions; other control characters are
    // rejected.
    assert_eq!(read("\"a\rn\nc\"", EXT).unwrap().get_string().len(), 5);
    let root = read_with_error("\"a\u{c}n\nc\"", EXT);
    assert!(!root.unwrap_err().message.is_empty());
}

#[test]
fn max_nesting() {
    let read_at = |json: &str, max_depth| {
        super::json_reader::read(json.as_bytes(), JSON_PARSE_RFC, max_depth)
    };
    let json = r#"{"outer": { "inner": {"foo": true}}}"#;
    assert!(read_at(json, 3).is_none());
    assert!(read_at(json, 4).is_some());
    // Empty dicts and empty lists at the max depth both fail once it is exceeded.
    let empty_dict_json = r#"{"outer": { "inner": {}}}"#;
    assert!(read_at(empty_dict_json, 3).is_none());
    assert!(read_at(empty_dict_json, 4).is_some());
    let empty_list_json = r#"{"outer": { "inner": []}}"#;
    assert!(read_at(empty_list_json, 3).is_none());
    assert!(read_at(empty_list_json, 4).is_some());
}

#[test]
fn decode_4_byte_utf8_char() {
    let root = read(
        "[\"\u{1F607}\",[],[],[],{\"google:suggesttype\":[]}]",
        JSON_PARSE_RFC,
    )
    .unwrap();
    let list = root.get_list();
    assert_eq!(list.len(), 5);
    assert_eq!(list[0].get_string(), "\u{1F607}");
}

#[test]
fn decode_unicode_non_character() {
    let mut cases = vec!["FDD0", "FDDF", "FDEF", "FFFE", "FFFF"]
        .into_iter()
        .map(|c| format!("[\"\\u{c}\"]"))
        .collect::<Vec<_>>();
    // U+01FFFE through U+10FFFF, as surrogate pairs.
    for plane in 1..=0x10u32 {
        let high = 0xD800 + ((((plane << 16) | 0xFFFE) - 0x1_0000) >> 10);
        for low in ["DFFE", "DFFF"] {
            cases.push(format!("[\"\\u{high:04X}\\u{low}\"]"));
        }
    }
    assert_eq!(cases.len(), 37);
    assert!(cases.contains(&"[\"\\uD83F\\uDFFE\"]".to_owned()));
    assert!(cases.contains(&"[\"\\uDBFF\\uDFFF\"]".to_owned()));
    for case in cases {
        assert!(read(&case, EXT).is_some(), "{case}");
    }
}

#[test]
fn decode_negative_escape_sequence() {
    assert!(read("[\"\\x-A\"]", EXT).is_none());
    assert!(read("[\"\\u-00A\"]", EXT).is_none());
}

#[test]
fn replace_invalid_characters() {
    // U+D800 is a lone high surrogate; each of its three UTF-8 bytes is replaced.
    let value = read_bytes(b"\"\xED\xA0\x80\"", JSON_REPLACE_INVALID_CHARACTERS).unwrap();
    assert_eq!(value.get_string(), U_FFFD.repeat(3));
    // U+DFFF is a lone low surrogate.
    let value = read_bytes(b"\"\xED\xBF\xBF\"", JSON_REPLACE_INVALID_CHARACTERS).unwrap();
    assert_eq!(value.get_string(), U_FFFD.repeat(3));
}

#[test]
fn replace_invalid_utf16_escape_sequence() {
    let value = read("\"_\\uD800_\"", JSON_REPLACE_INVALID_CHARACTERS).unwrap();
    assert_eq!(value.get_string(), format!("_{U_FFFD}_"));
    let value = read("\"_\\uDFFF_\"", JSON_REPLACE_INVALID_CHARACTERS).unwrap();
    assert_eq!(value.get_string(), format!("_{U_FFFD}_"));
}

#[test]
fn invalid_utf16_high_surrogates() {
    // U+DBAA expects a low surrogate, which U+001E is not, so the pair becomes one U+FFFD.
    let surrogate_and_dquote = r#""\udbaa\u001e""#;
    let value = read(surrogate_and_dquote, JSON_REPLACE_INVALID_CHARACTERS).unwrap();
    assert_eq!(value.get_string(), U_FFFD);
    assert!(read(surrogate_and_dquote, EXT).is_none());
}

#[test]
fn invalid_utf16_high_surrogates_and_escapes() {
    // The lone U+DBAA is replaced and the following backslash still begins the escape \".
    let surrogate_and_dquote = r#""\udbaa\"abc""#;
    let value = read(surrogate_and_dquote, JSON_REPLACE_INVALID_CHARACTERS).unwrap();
    assert_eq!(value.get_string(), format!("{U_FFFD}\"abc"));
    assert!(read(surrogate_and_dquote, EXT).is_none());
}

#[test]
fn parse_number_errors() {
    for (input, parse_success, value) in [
        ("1", true, 1.0),
        ("2.", false, 0.0),
        ("42", true, 42.0),
        ("6e", false, 0.0),
        ("43e2", true, 4300.0),
        ("43e-", false, 0.0),
        ("9e-3", true, 0.009),
        ("2e+", false, 0.0),
        ("2e+2", true, 200.0),
    ] {
        let result = read(input, EXT);
        assert_eq!(result.is_some(), parse_success, "{input}");
        if let Some(result) = result {
            assert!(result.is_double() || result.is_int());
            assert_eq!(result.get_double(), value, "{input}");
        }
    }
}

#[test]
fn unterminated_inputs() {
    for input in [
        "/",
        "//",
        "/*",
        "\"xxxxxx",
        "\"",
        "{   ",
        "[\t",
        "tru",
        "fals",
        "nul",
        "\"\\x",
        "\"\\x2",
        "\"\\u123",
        "\"\\uD803\\u",
        "\"\\",
        "\"\\/",
    ] {
        assert!(read(input, EXT).is_none(), "{input:?}");
    }
}

#[test]
fn line_column_counting() {
    for (input, error_line, error_column) in [
        // Line and column counts are 1-based, not 0-based.
        ("q_is_not_the_start_of_any_valid_JSON_token", 1, 1),
        ("[2,4,6 8", 1, 8),
        ("[2,4,6\t8", 1, 8),
        ("[2,4,6\n8", 2, 1),
        ("[\n0,\n1,\n2,\n3,4,5,6 7,\n8,\n9\n]", 5, 9),
        // Same as the previous example, but with "\r\n"s instead of "\n"s.
        ("[\r\n0,\r\n1,\r\n2,\r\n3,4,5,6 7,\r\n8,\r\n9\r\n]", 5, 9),
        // Unescaped line breaks within a string are accepted with JSON_ALLOW_NEWLINES_IN_STRINGS.
        ("[\"3\n1\" 4", 2, 4),
        ("[\"3\r\n1\" 4", 2, 4),
    ] {
        let root = read_with_error(input, JSON_PARSE_RFC | JSON_ALLOW_NEWLINES_IN_STRINGS);
        let error = root.unwrap_err();
        assert_eq!(
            (error.line, error.column),
            (error_line, error_column),
            "{input:?}"
        );
    }
}

#[test]
fn chromium_extensions() {
    // Each parses with JSON_PARSE_CHROMIUM_EXTENSIONS, or with its own option, and fails with JSON_PARSE_RFC.
    for (input, option) in [
        ("{ /* comment */ \"foo\": 3 }", JSON_ALLOW_COMMENTS),
        ("{ // comment\n \"foo\": 3 }", JSON_ALLOW_COMMENTS),
        ("[\"\\xAB\"]", JSON_ALLOW_X_ESCAPES),
        ("[\"\n\"]", JSON_ALLOW_NEWLINES_IN_STRINGS),
        ("[\"\r\"]", JSON_ALLOW_NEWLINES_IN_STRINGS),
    ] {
        assert!(read_with_error(input, JSON_PARSE_RFC).is_err(), "{input:?}");
        assert!(
            read_with_error(input, JSON_PARSE_RFC | option).is_ok(),
            "{input:?}"
        );
        assert!(read_with_error(input, EXT).is_ok(), "{input:?}");
        assert!(read_with_error(input, EXT & !option).is_err(), "{input:?}");
    }
}

#[test]
fn unescaped_controls() {
    // ECMA-404 section 9: characters from 0x00 to 0x1f must be escaped.
    for c in 0x00u8..=0x1f {
        let input = [b'"', c, b'o', b'o', b'"'];
        assert!(read_bytes(&input, JSON_PARSE_RFC).is_none());
        let should_parse_with_extensions = c == b'\r' || c == b'\n';
        assert_eq!(
            read_bytes(&input, EXT).is_some(),
            should_parse_with_extensions,
            "{c:#x}"
        );
    }
}

#[test]
fn reading_json_into_dict_and_list() {
    let read_list =
        |json: &str| super::json_reader::read_list(json.as_bytes(), EXT, ABSOLUTE_MAX_DEPTH);
    let read_dict =
        |json: &str| super::json_reader::read_dict(json.as_bytes(), EXT, ABSOLUTE_MAX_DEPTH);
    assert!(read_list("[1, 2, 3]").is_some());
    assert!(read_list("{}").is_none());
    assert!(read_dict("{}").is_some());
    assert!(read_dict("[1, 2, 3]").is_none());
}

/// This port's own: a JSONReader::Error carries serde_json_lenient's message with its position, and
/// ToString prefixes the line and column.
#[test]
fn error_message_and_to_string() {
    let error = read_with_error("[2,4,6 8", JSON_PARSE_RFC).unwrap_err();
    assert_eq!(error.message, "expected `,` or `]` at line 1 column 8");
    assert_eq!(
        error.to_display_string(),
        "line 1, column 8: expected `,` or `]` at line 1 column 8"
    );
    // The visitor's depth error takes the position the Deserializer reached: the 200th list closes before the
    // error is placed.
    let deep = "[".repeat(200) + &"]".repeat(200);
    let error = read_and_return_value_with_error(deep.as_bytes(), JSON_PARSE_RFC).unwrap_err();
    assert_eq!(
        error.message,
        "recursion limit exceeded at line 1 column 201"
    );
    let shallow = "[".repeat(199) + &"]".repeat(199);
    assert!(read_and_return_value_with_error(shallow.as_bytes(), JSON_PARSE_RFC).is_ok());
}
