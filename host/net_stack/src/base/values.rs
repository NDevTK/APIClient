//! Chromium base/values.cc at 159.0.8154.112: Value, the tree JSONReader builds, with the accessors its readers
//! use. A double is stored as given; JSONReader never produces a non-finite one.

use std::collections::BTreeMap;

/// Value: one of Value::Type's kinds. Binary (BLOB) values are not built: no reader of this crate's JSON
/// produces one.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None,
    Bool(bool),
    Int(i32),
    Double(f64),
    String(String),
    Dict(DictValue),
    List(ListValue),
}

/// ListValue.
pub type ListValue = Vec<Value>;

/// DictValue: string keys in byte order, as base::flat_map<std::string, Value> keeps them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictValue {
    storage: BTreeMap<String, Value>,
}

impl Value {
    pub fn is_none(&self) -> bool {
        matches!(self, Value::None)
    }

    pub fn is_bool(&self) -> bool {
        matches!(self, Value::Bool(_))
    }

    pub fn is_int(&self) -> bool {
        matches!(self, Value::Int(_))
    }

    pub fn is_double(&self) -> bool {
        matches!(self, Value::Double(_))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    pub fn is_dict(&self) -> bool {
        matches!(self, Value::Dict(_))
    }

    pub fn is_list(&self) -> bool {
        matches!(self, Value::List(_))
    }

    pub fn get_if_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn get_if_int(&self) -> Option<i32> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    /// GetIfDouble: an int widens to a double.
    pub fn get_if_double(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(f64::from(*i)),
            Value::Double(d) => Some(*d),
            _ => None,
        }
    }

    pub fn get_if_string(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn get_if_dict(&self) -> Option<&DictValue> {
        match self {
            Value::Dict(d) => Some(d),
            _ => None,
        }
    }

    pub fn get_if_list(&self) -> Option<&ListValue> {
        match self {
            Value::List(l) => Some(l),
            _ => None,
        }
    }

    /// GetBool: DCHECKs is_bool.
    pub fn get_bool(&self) -> bool {
        self.get_if_bool().expect("GetBool on a non-bool Value")
    }

    /// GetInt: DCHECKs is_int.
    pub fn get_int(&self) -> i32 {
        self.get_if_int().expect("GetInt on a non-int Value")
    }

    /// GetDouble: an int or a double; CHECKs one of the two.
    pub fn get_double(&self) -> f64 {
        self.get_if_double()
            .expect("GetDouble on a Value neither int nor double")
    }

    /// GetString: DCHECKs is_string.
    pub fn get_string(&self) -> &str {
        self.get_if_string()
            .expect("GetString on a non-string Value")
    }

    /// GetDict: DCHECKs is_dict.
    pub fn get_dict(&self) -> &DictValue {
        self.get_if_dict().expect("GetDict on a non-dict Value")
    }

    /// GetList: DCHECKs is_list.
    pub fn get_list(&self) -> &ListValue {
        self.get_if_list().expect("GetList on a non-list Value")
    }

    /// TakeDict.
    pub fn take_dict(self) -> DictValue {
        match self {
            Value::Dict(d) => d,
            _ => panic!("TakeDict on a non-dict Value"),
        }
    }

    /// TakeList.
    pub fn take_list(self) -> ListValue {
        match self {
            Value::List(l) => l,
            _ => panic!("TakeList on a non-list Value"),
        }
    }
}

impl DictValue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn size(&self) -> usize {
        self.storage.len()
    }

    pub fn is_empty(&self) -> bool {
        self.storage.is_empty()
    }

    /// Set: replaces any value under `key`, and answers the stored one.
    pub fn set(&mut self, key: &str, value: Value) -> &mut Value {
        let slot = self.storage.entry(key.to_owned()).or_insert(Value::None);
        *slot = value;
        slot
    }

    pub fn find(&self, key: &str) -> Option<&Value> {
        self.storage.get(key)
    }

    pub fn find_bool(&self, key: &str) -> Option<bool> {
        self.find(key).and_then(Value::get_if_bool)
    }

    pub fn find_int(&self, key: &str) -> Option<i32> {
        self.find(key).and_then(Value::get_if_int)
    }

    /// FindDouble: an int widens to a double.
    pub fn find_double(&self, key: &str) -> Option<f64> {
        self.find(key).and_then(Value::get_if_double)
    }

    pub fn find_string(&self, key: &str) -> Option<&str> {
        self.find(key).and_then(Value::get_if_string)
    }

    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        self.find(key).and_then(Value::get_if_dict)
    }

    pub fn find_list(&self, key: &str) -> Option<&ListValue> {
        self.find(key).and_then(Value::get_if_list)
    }

    /// The entries in key order, as the dict's iterators visit them.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.storage.iter().map(|(k, v)| (k.as_str(), v))
    }
}
