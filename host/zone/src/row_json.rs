//! Readers over a row the engine stated as JSON, each refusing a member of another shape with the reason: the
//! row is input, so nothing absent is defaulted.

use serde_json::{Map, Value};

/// A reading, or why the row is refused.
pub type Read<T> = Result<T, String>;

pub fn member<'a>(o: &'a Map<String, Value>, key: &str) -> Read<&'a Value> {
    o.get(key).ok_or_else(|| format!("no `{key}`"))
}

pub fn object<'a>(v: &'a Value, what: &str) -> Read<&'a Map<String, Value>> {
    v.as_object()
        .ok_or_else(|| format!("`{what}` is not an object"))
}

pub fn array<'a>(v: &'a Value, what: &str) -> Read<&'a Vec<Value>> {
    v.as_array()
        .ok_or_else(|| format!("`{what}` is not an array"))
}

pub fn text(v: &Value, what: &str) -> Read<String> {
    v.as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("`{what}` is not a string"))
}

pub fn flag(v: &Value, what: &str) -> Read<bool> {
    v.as_bool()
        .ok_or_else(|| format!("`{what}` is not a boolean"))
}

pub fn str_of(o: &Map<String, Value>, key: &str) -> Read<String> {
    text(member(o, key)?, key)
}

pub fn bool_of(o: &Map<String, Value>, key: &str) -> Read<bool> {
    flag(member(o, key)?, key)
}

/// An optional text member: absent is None, which the engine's absence states.
pub fn text_if(o: &Map<String, Value>, key: &str) -> Read<Option<String>> {
    o.get(key).map(|v| text(v, key)).transpose()
}

pub fn count(o: &Map<String, Value>, key: &str) -> Read<u64> {
    member(o, key)?
        .as_u64()
        .ok_or_else(|| format!("`{key}` is not a count"))
}

pub fn texts(v: &Value, what: &str) -> Read<Vec<String>> {
    array(v, what)?.iter().map(|x| text(x, what)).collect()
}

/// An optional list member: absent is the empty list, which the engine's absence states.
pub fn texts_if(o: &Map<String, Value>, key: &str) -> Read<Vec<String>> {
    o.get(key).map_or(Ok(Vec::new()), |v| texts(v, key))
}
