//! Locales, without a page: tags and their canonical forms, and the formats of numbers and dates, from the Unicode CLDR and as ICU
//! and Chromium 159 apply it.
//!
//! Residual: `tests/chrome.mjs` finds about one format in a thousand that Chrome writes otherwise, for what its ICU says apart from
//! CLDR's packages: amounts of money in a language's text with the digits of another, and times in some calendars that are not the
//! usual one of the locale. The diff that asks Chrome for these patterns too, as `cldr.mjs` asks it for others, builds it; until then
//! such a text differs from Chrome's in the place of a sign or in a zero.
#![forbid(unsafe_code)]

pub mod calendar;
pub mod collate;
pub mod data;
pub mod date;
pub mod decimal;
pub mod duration;
pub mod info;
pub mod list;
pub mod names;
pub mod number;
pub mod pattern;
pub mod plural;
pub mod range;
pub mod resolve;
pub mod tag;
pub mod zone;
