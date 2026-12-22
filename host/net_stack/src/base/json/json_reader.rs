//! Chromium base/json/json_reader.cc at 159.0.8154.112, with the serde_json_lenient wrapper it calls
//! (third_party/rust/serde_json_lenient/v0_2/wrapper/lib.rs and visitor.rs): JSON text into a Value, through
//! serde_json_lenient's Deserializer configured by JSONParserOptions.

use crate::base::values::{DictValue, ListValue, Value};
use crate::third_party::serde_json_lenient::de::{Deserializer, MapAccess, SeqAccess, Visitor};
use crate::third_party::serde_json_lenient::error::{Error, Result};
use crate::third_party::serde_json_lenient::read::SliceRead;

/// JSONParserOptions: RFC 8259 when 0.
pub type JsonParserOptions = u32;
pub const JSON_PARSE_RFC: JsonParserOptions = 0;
pub const JSON_ALLOW_TRAILING_COMMAS: JsonParserOptions = 1 << 0;
/// Replaces invalid code points (lone surrogates, invalid UTF-8) with U+FFFD instead of failing.
pub const JSON_REPLACE_INVALID_CHARACTERS: JsonParserOptions = 1 << 1;
/// Allows C (/* */) and C++ (//) comments.
pub const JSON_ALLOW_COMMENTS: JsonParserOptions = 1 << 2;
pub const JSON_ALLOW_VERT_TAB: JsonParserOptions = 1 << 3;
/// Permits \xNN escapes, NN being the code point U+00NN.
pub const JSON_ALLOW_X_ESCAPES: JsonParserOptions = 1 << 4;
/// Permits a raw \r or \n in a string.
pub const JSON_ALLOW_NEWLINES_IN_STRINGS: JsonParserOptions = 1 << 5;
pub const JSON_PARSE_CHROMIUM_EXTENSIONS: JsonParserOptions =
    JSON_ALLOW_COMMENTS | JSON_ALLOW_NEWLINES_IN_STRINGS | JSON_ALLOW_X_ESCAPES;

/// internal::kAbsoluteMaxDepth (json_common.h): the nesting JSONReader's entry points allow, the top level
/// counting as one.
pub const ABSOLUTE_MAX_DEPTH: usize = 200;

/// The UTF-8 byte order mark, skipped at the start of the input.
const UTF8_BOM: [u8; 3] = [0xef, 0xbb, 0xbf];

/// JSONReader::Error: the Deserializer's message and its one-based line and column, -1 where they do not fit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonReaderError {
    pub message: String,
    pub line: i32,
    pub column: i32,
}

impl JsonReaderError {
    /// Error::ToString.
    pub fn to_display_string(&self) -> String {
        format!(
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

/// RecursionDepthCheck: the containers still allowed to open.
#[derive(Clone, Copy)]
struct RecursionDepthCheck(usize);

impl RecursionDepthCheck {
    fn recurse(self) -> Result<RecursionDepthCheck> {
        match self.0.checked_sub(1) {
            Some(remaining) => Ok(RecursionDepthCheck(remaining)),
            None => Err(Error::custom("recursion limit exceeded")),
        }
    }
}

/// DeserializationTarget: where a visited value goes.
enum DeserializationTarget<'c, 'k> {
    List(&'c mut ListValue),
    Dict(&'c mut DictValue, &'k str),
}

/// ValueVisitor: stores each visited value into its target, the list_append_* and dict_set_* functions of
/// json_reader.cc. An integer outside i32 becomes a double (JSONReaderTest.LargerIntIsLossy).
struct ValueVisitor<'c, 'k> {
    aggregate: DeserializationTarget<'c, 'k>,
    recursion_depth_check: RecursionDepthCheck,
}

impl ValueVisitor<'_, '_> {
    /// Appends or sets `value`.
    fn store(self, value: Value) -> Result<()> {
        match self.aggregate {
            DeserializationTarget::List(ctx) => ctx.push(value),
            DeserializationTarget::Dict(ctx, key) => {
                ctx.set(key, value);
            }
        }
        Ok(())
    }
}

impl Visitor for ValueVisitor<'_, '_> {
    fn visit_unit(self) -> Result<()> {
        self.store(Value::None)
    }

    fn visit_bool(self, value: bool) -> Result<()> {
        self.store(Value::Bool(value))
    }

    fn visit_i64(self, value: i64) -> Result<()> {
        match i32::try_from(value) {
            Ok(value) => self.store(Value::Int(value)),
            Err(_) => self.store(Value::Double(value as f64)),
        }
    }

    fn visit_u64(self, value: u64) -> Result<()> {
        match i32::try_from(value) {
            Ok(value) => self.store(Value::Int(value)),
            Err(_) => self.store(Value::Double(value as f64)),
        }
    }

    fn visit_f64(self, value: f64) -> Result<()> {
        self.store(Value::Double(value))
    }

    fn visit_str(self, value: &str) -> Result<()> {
        self.store(Value::String(value.to_owned()))
    }

    fn visit_map(self, access: &mut MapAccess<'_, '_>) -> Result<()> {
        let recursion_depth_check = self.recursion_depth_check.recurse()?;
        let inner = match self.aggregate {
            DeserializationTarget::List(ctx) => {
                ctx.push(Value::Dict(DictValue::new()));
                ctx.last_mut().expect("the dict was just appended")
            }
            DeserializationTarget::Dict(ctx, key) => ctx.set(key, Value::Dict(DictValue::new())),
        };
        let Value::Dict(inner) = inner else {
            unreachable!("the stored value is the dict");
        };
        while let Some(key) = access.next_key()? {
            access.next_value(ValueVisitor {
                aggregate: DeserializationTarget::Dict(&mut *inner, &key),
                recursion_depth_check,
            })?;
        }
        Ok(())
    }

    fn visit_seq(self, access: &mut SeqAccess<'_, '_>) -> Result<()> {
        let recursion_depth_check = self.recursion_depth_check.recurse()?;
        let inner = match self.aggregate {
            DeserializationTarget::List(ctx) => {
                ctx.push(Value::List(ListValue::new()));
                ctx.last_mut().expect("the list was just appended")
            }
            DeserializationTarget::Dict(ctx, key) => ctx.set(key, Value::List(ListValue::new())),
        };
        let Value::List(inner) = inner else {
            unreachable!("the stored value is the list");
        };
        while access.next_element(ValueVisitor {
            aggregate: DeserializationTarget::List(&mut *inner),
            recursion_depth_check,
        })? {}
        Ok(())
    }
}

/// decode_json: the value `json` holds after an optional BOM, appended to `ctx`, or the Deserializer's error.
fn decode_json(
    json: &[u8],
    options: JsonParserOptions,
    max_depth: usize,
) -> std::result::Result<Value, Error> {
    debug_assert!(max_depth >= 1, "max_depth counts the top level");
    let json = json.strip_prefix(&UTF8_BOM).unwrap_or(json);
    let mut deserializer = Deserializer::new(SliceRead::new(
        json,
        options & JSON_REPLACE_INVALID_CHARACTERS != 0,
        options & JSON_ALLOW_NEWLINES_IN_STRINGS != 0,
        false,
        options & JSON_ALLOW_VERT_TAB != 0,
        options & JSON_ALLOW_X_ESCAPES != 0,
    ));
    deserializer.set_ignore_trailing_commas(options & JSON_ALLOW_TRAILING_COMMAS != 0);
    deserializer.set_allow_comments(options & JSON_ALLOW_COMMENTS != 0);
    let mut list = ListValue::new();
    deserializer.deserialize_any(ValueVisitor {
        aggregate: DeserializationTarget::List(&mut list),
        // The top level counts as one.
        recursion_depth_check: RecursionDepthCheck(max_depth - 1),
    })?;
    deserializer.end()?;
    Ok(list.pop().expect("a parsed value was appended"))
}

/// DecodeJSONInRust: decode_json's error as JSONReader::Error.
fn decode_json_in_rust(
    json: &[u8],
    options: JsonParserOptions,
    max_depth: usize,
) -> std::result::Result<Value, JsonReaderError> {
    decode_json(json, options, max_depth).map_err(|err| JsonReaderError {
        message: err.to_string(),
        line: i32::try_from(err.line).unwrap_or(-1),
        column: i32::try_from(err.column).unwrap_or(-1),
    })
}

/// JSONReader::Read.
pub fn read(json: &[u8], options: JsonParserOptions, max_depth: usize) -> Option<Value> {
    decode_json_in_rust(json, options, max_depth).ok()
}

/// JSONReader::ReadDict: None unless the value is a dict.
pub fn read_dict(json: &[u8], options: JsonParserOptions, max_depth: usize) -> Option<DictValue> {
    read(json, options, max_depth)
        .filter(Value::is_dict)
        .map(Value::take_dict)
}

/// JSONReader::ReadList: None unless the value is a list.
pub fn read_list(json: &[u8], options: JsonParserOptions, max_depth: usize) -> Option<ListValue> {
    read(json, options, max_depth)
        .filter(Value::is_list)
        .map(Value::take_list)
}

/// JSONReader::ReadAndReturnValueWithError, at kAbsoluteMaxDepth.
pub fn read_and_return_value_with_error(
    json: &[u8],
    options: JsonParserOptions,
) -> std::result::Result<Value, JsonReaderError> {
    decode_json_in_rust(json, options, ABSOLUTE_MAX_DEPTH)
}
