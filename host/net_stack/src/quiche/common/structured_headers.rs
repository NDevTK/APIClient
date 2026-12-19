//! quiche/common/structured_headers.cc at 0b2bc13f: the Structured Field values of RFC 9651 (Items, Parameters,
//! Inner Lists, Lists and Dictionaries) and their serialization (RFC 9651 §4.1 Serializing Structured Fields),
//! which the RFC 9218 priority field a request carries is written with. Chrome 155's quiche predates RFC 9651's
//! Dates and Display Strings, and so does this model. Strings, tokens and keys hold bytes, as quiche's
//! std::string does, so serialization refuses what is not ASCII.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// The integer range of RFC 9651 §3.3.1 Integers.
const MAX_INTEGER: i64 = 999_999_999_999_999;
const MIN_INTEGER: i64 = -999_999_999_999_999;

/// The smallest double that rounds up to 1e12 when serialized, past an sh-decimal's twelve integer digits.
const TOO_LARGE_DECIMAL: f64 = 1e12 - 0.0005;

/// Item: a bare item of one of RFC 9651 §3.3's types, or null, which quiche's default constructor makes and
/// serialization refuses.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Item {
    #[default]
    Null,
    Integer(i64),
    Decimal(f64),
    String(Vec<u8>),
    Token(Vec<u8>),
    ByteSequence(Vec<u8>),
    Boolean(bool),
}

/// Item::ItemType.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemType {
    Null,
    Integer,
    Decimal,
    String,
    Token,
    ByteSequence,
    Boolean,
}

impl Item {
    /// Item(Item::string, value).
    pub fn string(value: impl Into<Vec<u8>>) -> Self {
        Item::String(value.into())
    }

    /// Item(Item::token, value).
    pub fn token(value: impl Into<Vec<u8>>) -> Self {
        Item::Token(value.into())
    }

    /// Item(Item::byte_sequence, value).
    pub fn byte_sequence(value: impl Into<Vec<u8>>) -> Self {
        Item::ByteSequence(value.into())
    }

    pub fn item_type(&self) -> ItemType {
        match self {
            Item::Null => ItemType::Null,
            Item::Integer(_) => ItemType::Integer,
            Item::Decimal(_) => ItemType::Decimal,
            Item::String(_) => ItemType::String,
            Item::Token(_) => ItemType::Token,
            Item::ByteSequence(_) => ItemType::ByteSequence,
            Item::Boolean(_) => ItemType::Boolean,
        }
    }

    pub fn get_if_integer(&self) -> Option<i64> {
        match self {
            Item::Integer(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_if_decimal(&self) -> Option<f64> {
        match self {
            Item::Decimal(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_if_boolean(&self) -> Option<bool> {
        match self {
            Item::Boolean(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_if_string(&self) -> Option<&[u8]> {
        match self {
            Item::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn get_if_token(&self) -> Option<&[u8]> {
        match self {
            Item::Token(value) => Some(value),
            _ => None,
        }
    }

    pub fn get_if_byte_sequence(&self) -> Option<&[u8]> {
        match self {
            Item::ByteSequence(value) => Some(value),
            _ => None,
        }
    }
}

/// ItemTypeToString.
pub fn item_type_to_string(item_type: ItemType) -> &'static str {
    match item_type {
        ItemType::Null => "null",
        ItemType::Integer => "integer",
        ItemType::Decimal => "decimal",
        ItemType::String => "string",
        ItemType::Token => "token",
        ItemType::ByteSequence => "byte sequence",
        ItemType::Boolean => "boolean",
    }
}

/// tchar (RFC 9110 §5.6.2 Tokens), plus ":" and "/", the characters of an sf-token (RFC 9651 §3.3.4 Tokens).
fn is_token_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~:/".contains(&c)
}

/// The characters of a key (RFC 9651 §3.1.2 Parameters).
fn is_key_char(c: u8) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-.*".contains(&c)
}

/// IsValidToken: whether `str` serializes as a Token (RFC 9651 §4.1.7 Serializing a Token).
pub fn is_valid_token(str: &[u8]) -> bool {
    match str.first() {
        Some(&first) if first.is_ascii_alphabetic() || first == b'*' => {
            str.iter().all(|&c| is_token_char(c))
        }
        _ => false,
    }
}

/// Parameters, in order (RFC 9651 §3.1.2 Parameters).
pub type Parameters = Vec<(Vec<u8>, Item)>;

/// ParameterizedItem: an Item with its Parameters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParameterizedItem {
    pub item: Item,
    pub params: Parameters,
}

impl ParameterizedItem {
    pub fn new(item: Item, params: Parameters) -> Self {
        Self { item, params }
    }
}

/// InnerList: Items with Parameters of their own (RFC 9651 §3.1.1 Inner Lists).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InnerList {
    pub items: Vec<ParameterizedItem>,
    pub params: Parameters,
}

impl InnerList {
    pub fn new(items: Vec<ParameterizedItem>, params: Parameters) -> Self {
        Self { items, params }
    }
}

/// ParameterizedMember: a List or Dictionary member, an Item or an Inner List with Parameters. Empty is quiche's
/// default-constructed member, which only Dictionary's key accessor makes and serialization refuses.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ParameterizedMember {
    #[default]
    Empty,
    Item(ParameterizedItem),
    InnerList(InnerList),
}

impl ParameterizedMember {
    /// ParameterizedMember(Item, Parameters).
    pub fn item(item: Item, params: Parameters) -> Self {
        ParameterizedMember::Item(ParameterizedItem::new(item, params))
    }

    /// ParameterizedMember(std::vector<ParameterizedItem>, Parameters).
    pub fn inner_list(items: Vec<ParameterizedItem>, params: Parameters) -> Self {
        ParameterizedMember::InnerList(InnerList::new(items, params))
    }

    pub fn get_if_item(&self) -> Option<&ParameterizedItem> {
        match self {
            ParameterizedMember::Item(item) => Some(item),
            _ => None,
        }
    }

    pub fn get_if_inner_list(&self) -> Option<&InnerList> {
        match self {
            ParameterizedMember::InnerList(inner_list) => Some(inner_list),
            _ => None,
        }
    }

    pub fn get_with_params_if_item(&self) -> Option<(&Item, &Parameters)> {
        self.get_if_item().map(|item| (&item.item, &item.params))
    }

    pub fn get_with_params_if_inner_list(&self) -> Option<(&Vec<ParameterizedItem>, &Parameters)> {
        self.get_if_inner_list()
            .map(|inner_list| (&inner_list.items, &inner_list.params))
    }
}

/// A List (RFC 9651 §3.1 Lists).
pub type List = Vec<ParameterizedMember>;

/// Dictionary: members in order, looked up by key (RFC 9651 §3.2 Dictionaries).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dictionary {
    members: Vec<(Vec<u8>, ParameterizedMember)>,
}

impl Dictionary {
    pub fn new(members: Vec<(Vec<u8>, ParameterizedMember)>) -> Self {
        Self { members }
    }

    pub fn iter(&self) -> impl Iterator<Item = &(Vec<u8>, ParameterizedMember)> {
        self.members.iter()
    }

    /// at(idx): the member at `idx`, which is in range.
    pub fn at(&self, idx: usize) -> &ParameterizedMember {
        &self.members[idx].1
    }

    pub fn at_mut(&mut self, idx: usize) -> &mut ParameterizedMember {
        &mut self.members[idx].1
    }

    /// operator[](key): the member named `key`, appended empty when there is none.
    pub fn get_or_insert(&mut self, key: &[u8]) -> &mut ParameterizedMember {
        let idx = match self.members.iter().position(|(k, _)| k == key) {
            Some(idx) => idx,
            None => {
                self.members
                    .push((key.to_vec(), ParameterizedMember::Empty));
                self.members.len() - 1
            }
        };
        &mut self.members[idx].1
    }

    /// at(key): the member named `key`, which is present.
    pub fn at_key(&self, key: &[u8]) -> &ParameterizedMember {
        &self
            .find(key)
            .expect("Provided key not found in dictionary")
            .1
    }

    pub fn find(&self, key: &[u8]) -> Option<&(Vec<u8>, ParameterizedMember)> {
        self.members.iter().find(|(k, _)| k == key)
    }

    pub fn contains(&self, key: &[u8]) -> bool {
        self.find(key).is_some()
    }

    pub fn clear(&mut self) {
        self.members.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    pub fn len(&self) -> usize {
        self.members.len()
    }
}

/// StructuredHeaderSerializer: writes values into `output`. Each write returns false when serialization fails, and
/// the output is then discarded.
#[derive(Default)]
struct StructuredHeaderSerializer {
    output: Vec<u8>,
}

impl StructuredHeaderSerializer {
    /// RFC 9651 §4.1.1 Serializing a List.
    #[must_use]
    fn write_list(&mut self, value: &List) -> bool {
        for (i, member) in value.iter().enumerate() {
            if i > 0 {
                self.output.extend_from_slice(b", ");
            }
            if !self.write_parameterized_member(member) {
                return false;
            }
        }
        true
    }

    /// RFC 9651 §4.1.3 Serializing an Item.
    #[must_use]
    fn write_item(&mut self, value: &ParameterizedItem) -> bool {
        self.write_bare_item(&value.item) && self.write_parameters(&value.params)
    }

    /// RFC 9651 §4.1.3.1 Serializing a Bare Item.
    #[must_use]
    fn write_bare_item(&mut self, value: &Item) -> bool {
        match value {
            // RFC 9651 §4.1.6 Serializing a String.
            Item::String(string) => {
                self.output.push(b'"');
                for &c in string {
                    if !(b' '..=b'~').contains(&c) {
                        return false;
                    }
                    if c == b'\\' || c == b'"' {
                        self.output.push(b'\\');
                    }
                    self.output.push(c);
                }
                self.output.push(b'"');
                true
            }
            // RFC 9651 §4.1.7 Serializing a Token.
            Item::Token(token) => {
                if !is_valid_token(token) {
                    return false;
                }
                self.output.extend_from_slice(token);
                true
            }
            // RFC 9651 §4.1.8 Serializing a Byte Sequence.
            Item::ByteSequence(byte_sequence) => {
                self.output.push(b':');
                self.output
                    .extend_from_slice(STANDARD.encode(byte_sequence).as_bytes());
                self.output.push(b':');
                true
            }
            // RFC 9651 §4.1.4 Serializing an Integer.
            Item::Integer(value) => {
                if !(MIN_INTEGER..=MAX_INTEGER).contains(value) {
                    return false;
                }
                self.output.extend_from_slice(value.to_string().as_bytes());
                true
            }
            Item::Decimal(value) => self.write_decimal(*value),
            // RFC 9651 §4.1.9 Serializing a Boolean.
            Item::Boolean(value) => {
                self.output
                    .extend_from_slice(if *value { b"?1" } else { b"?0" });
                true
            }
            Item::Null => false,
        }
    }

    /// RFC 9651 §4.1.5 Serializing a Decimal: rounds to three places, half to even, and writes at least one
    /// fractional digit.
    #[must_use]
    fn write_decimal(&mut self, decimal_value: f64) -> bool {
        if !decimal_value.is_finite() || decimal_value.abs() >= TOO_LARGE_DECIMAL {
            return false;
        }
        // The sign is written apart, and -0 is written as "0.0".
        if decimal_value < 0.0 {
            self.output.push(b'-');
        }
        let mut decimal_value = decimal_value.abs();
        let remainder = decimal_value % 0.002;
        if remainder == 0.0005 {
            // Ends in exactly 0.0005, 0.0025, 0.0045 and so on: round down to the even digit.
            decimal_value -= 0.0005;
        } else if remainder == 0.0015 {
            // Ends in exactly 0.0015, 0.0035, 0.0055 and so on: round up to the even digit.
            decimal_value += 0.0005;
        } else {
            decimal_value = (decimal_value * 1000.0).round() / 1000.0;
        }
        // "%#.3f", then the trailing zeros after the point, keeping one digit.
        let formatted_number = format!("{decimal_value:.3}");
        let mut truncate_index = formatted_number
            .rfind(|c: char| c != '0')
            .expect("a formatted decimal has a point");
        if formatted_number.as_bytes()[truncate_index] == b'.' {
            truncate_index += 1;
        }
        self.output
            .extend_from_slice(&formatted_number.as_bytes()[..=truncate_index]);
        true
    }

    /// RFC 9651 §4.1.2 Serializing a Dictionary.
    #[must_use]
    fn write_dictionary(&mut self, value: &Dictionary) -> bool {
        for (i, (dict_key, dict_value)) in value.iter().enumerate() {
            if i > 0 {
                self.output.extend_from_slice(b", ");
            }
            if !self.write_key(dict_key) {
                return false;
            }
            match dict_value.get_if_item() {
                Some(item) if item.item == Item::Boolean(true) => {
                    if !self.write_parameters(&item.params) {
                        return false;
                    }
                }
                _ => {
                    self.output.push(b'=');
                    if !self.write_parameterized_member(dict_value) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// A List or Dictionary member's value (RFC 9651 §4.1.1 Serializing a List, step 1.1).
    #[must_use]
    fn write_parameterized_member(&mut self, value: &ParameterizedMember) -> bool {
        match value {
            ParameterizedMember::Item(item) => self.write_item(item),
            ParameterizedMember::InnerList(inner_list) => self.write_inner_list(inner_list),
            ParameterizedMember::Empty => {
                panic!("a member to serialize is an Item or an Inner List")
            }
        }
    }

    /// RFC 9651 §4.1.1.1 Serializing an Inner List.
    #[must_use]
    fn write_inner_list(&mut self, value: &InnerList) -> bool {
        self.output.push(b'(');
        for (i, member) in value.items.iter().enumerate() {
            if i > 0 {
                self.output.push(b' ');
            }
            if !self.write_item(member) {
                return false;
            }
        }
        self.output.push(b')');
        self.write_parameters(&value.params)
    }

    /// RFC 9651 §4.1.1.2 Serializing Parameters. A null value, an SH09 form, is written as a bare key, as
    /// Boolean true is.
    #[must_use]
    fn write_parameters(&mut self, value: &Parameters) -> bool {
        for (param_name, param_value) in value {
            self.output.push(b';');
            if !self.write_key(param_name) {
                return false;
            }
            if *param_value == Item::Null || *param_value == Item::Boolean(true) {
                continue;
            }
            self.output.push(b'=');
            if !self.write_bare_item(param_value) {
                return false;
            }
        }
        true
    }

    /// RFC 9651 §4.1.1.3 Serializing a Key.
    #[must_use]
    fn write_key(&mut self, value: &[u8]) -> bool {
        let Some(&first) = value.first() else {
            return false;
        };
        if !value.iter().all(|&c| is_key_char(c)) || !(first.is_ascii_lowercase() || first == b'*')
        {
            return false;
        }
        self.output.extend_from_slice(value);
        true
    }

    /// The output, which every write keeps ASCII.
    fn into_output(self) -> String {
        String::from_utf8(self.output).expect("a serialization writes ASCII")
    }
}

/// SerializeItem(const Item&).
pub fn serialize_bare_item(value: &Item) -> Option<String> {
    let mut s = StructuredHeaderSerializer::default();
    s.write_bare_item(value).then(|| s.into_output())
}

/// SerializeItem(const ParameterizedItem&).
pub fn serialize_item(value: &ParameterizedItem) -> Option<String> {
    let mut s = StructuredHeaderSerializer::default();
    s.write_item(value).then(|| s.into_output())
}

/// SerializeList.
pub fn serialize_list(value: &List) -> Option<String> {
    let mut s = StructuredHeaderSerializer::default();
    s.write_list(value).then(|| s.into_output())
}

/// SerializeDictionary.
pub fn serialize_dictionary(value: &Dictionary) -> Option<String> {
    let mut s = StructuredHeaderSerializer::default();
    s.write_dictionary(value).then(|| s.into_output())
}
