//! serde_json_lenient 0.2.4 (ec5b6e7782647f8e165e3d2e619dbe4541071cf7), the JSON parser Chrome 155.0.8059.84
//! builds for base::JSONReader (third_party/rust/serde_json_lenient/v0_2, with the features default,
//! float_roundtrip, std and unbounded_depth). Ported is what JSONReader's wrapper reaches: the Deserializer over a
//! SliceRead, driven through deserialize_any by one visitor, without serde's data model around it.

pub mod de;
pub mod error;
pub mod read;
