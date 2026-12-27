//! JSON text of a Value, as Chromium's base/json/json_writer.cc writes one with no options: compact, a double that is a whole
//! number without a fraction. A string has no more escaped than RFC 8259 §7 Strings asks, where Chromium escapes `<` too.

use std::fmt::Write;

use crate::base::values::{DictValue, Value};

/// Beyond this a double does not hold each whole number.
const MAX_WHOLE: f64 = 9_007_199_254_740_992.0;

/// `s` between quotes.
pub fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    write_string(s, &mut out);
    out
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => write!(out, "\\u{:04x}", u32::from(c)).expect("a String takes it"),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// JSONWriter::Write. A Value is made by this codebase or by the reader, which bounds its depth.
pub fn write(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, None, &mut out);
    out
}

/// JSONWriter::WriteWithOptions with OPTIONS_PRETTY_PRINT: a member of an object on a line of its own, for a person to read.
pub fn write_pretty(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, Some(0), &mut out);
    out + "\n"
}

/// `depth` is that of the value where lines are written, and none in the compact form.
fn write_value(value: &Value, depth: Option<usize>, out: &mut String) {
    match value {
        Value::None => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => write!(out, "{i}").expect("a String takes it"),
        Value::Double(d) => {
            assert!(d.is_finite(), "JSON has no number {d}");
            write!(out, "{d}").expect("a String takes it");
        }
        Value::String(s) => write_string(s, out),
        Value::List(all) => {
            let space = if depth.is_some() { " " } else { "" };
            out.push('[');
            for (k, one) in all.iter().enumerate() {
                out.push_str(if k > 0 { "," } else { "" });
                out.push_str(space);
                write_value(one, depth, out);
            }
            out.push_str(space);
            out.push(']');
        }
        Value::Dict(all) => write_dict(all, depth, out),
    }
}

fn write_dict(all: &DictValue, depth: Option<usize>, out: &mut String) {
    let line = |depth: Option<usize>, out: &mut String| {
        if let Some(depth) = depth {
            out.push('\n');
            out.extend(std::iter::repeat_n("   ", depth));
        }
    };
    let inside = depth.map(|depth| depth + 1);
    out.push('{');
    for (k, (name, one)) in all.iter().enumerate() {
        out.push_str(if k > 0 { "," } else { "" });
        line(inside, out);
        write_string(name, out);
        out.push_str(if depth.is_some() { ": " } else { ":" });
        write_value(one, inside, out);
    }
    line(depth, out);
    out.push('}');
}

impl From<bool> for Value {
    fn from(of: bool) -> Value {
        Value::Bool(of)
    }
}

impl From<&str> for Value {
    fn from(of: &str) -> Value {
        Value::String(of.to_owned())
    }
}

impl From<String> for Value {
    fn from(of: String) -> Value {
        Value::String(of)
    }
}

impl From<&String> for Value {
    fn from(of: &String) -> Value {
        Value::String(of.clone())
    }
}

/// A count or a number of this codebase's, each far below what a double holds whole.
impl From<u64> for Value {
    fn from(of: u64) -> Value {
        let double = of as f64;
        assert!(double <= MAX_WHOLE, "{of} is no number of JSON's");
        i32::try_from(of).map_or(Value::Double(double), Value::Int)
    }
}

impl From<usize> for Value {
    fn from(of: usize) -> Value {
        Value::from(of as u64)
    }
}

impl From<u32> for Value {
    fn from(of: u32) -> Value {
        Value::from(u64::from(of))
    }
}

impl From<u16> for Value {
    fn from(of: u16) -> Value {
        Value::Int(of.into())
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(of: Option<T>) -> Value {
        of.map_or(Value::None, Into::into)
    }
}

impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(of: Vec<T>) -> Value {
        Value::List(of.into_iter().map(Into::into).collect())
    }
}

impl<const N: usize> From<[(&str, Value); N]> for Value {
    fn from(of: [(&str, Value); N]) -> Value {
        let mut all = DictValue::new();
        for (name, value) in of {
            all.set(name, value);
        }
        Value::Dict(all)
    }
}

/// The text of a JSON object with these members, in the order of their names.
#[macro_export]
macro_rules! json_object {
    ($($name:literal: $value:expr),* $(,)?) => {{
        let mut all = $crate::base::values::DictValue::new();
        $(all.set($name, $crate::base::values::Value::from($value));)*
        $crate::base::json::json_writer::write(&$crate::base::values::Value::Dict(all))
    }};
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::json::json_reader::{ABSOLUTE_MAX_DEPTH, JSON_PARSE_RFC, read};

    #[test]
    fn what_is_written_is_read() {
        let texts = ["", "a\"\\/\u{8}\u{c}\n\r\t\u{1f}\u{7f}é\u{2028}\u{10ffff}<"];
        for text in texts {
            let of = read(quoted(text).as_bytes(), JSON_PARSE_RFC, ABSOLUTE_MAX_DEPTH);
            assert_eq!(of, Some(Value::from(text)));
        }
        assert_eq!(quoted("\u{1}\n<"), r#""\u0001\n<""#);
        let text = json_object!(
            "b": vec!["x", "y"],
            "a": None::<bool>,
            "n": 3_000_000_000u64,
            "k": 7usize,
            "t": true,
        );
        assert_eq!(
            text,
            r#"{"a":null,"b":["x","y"],"k":7,"n":3000000000,"t":true}"#
        );
        let whole = Value::List(vec![
            Value::Double(1.5),
            Value::Double(-0.0),
            Value::Int(-1),
        ]);
        assert_eq!(write(&whole), "[1.5,-0,-1]");
        let nested = Value::from([("b", whole), ("a", Value::from([("c", Value::None)]))]);
        let text = "{\n   \"a\": {\n      \"c\": null\n   },\n   \"b\": [ 1.5, -0, -1 ]\n}\n";
        assert_eq!(write_pretty(&nested), text);
    }
}
