//! css-color-adjust-1 §2 Preferred Color Schemes.

use crate::block::{Of, ValueReader};
use crate::grammar::Grammar;
use crate::keywords::Keyword;
use crate::parser::Text;
use crate::properties::Property;
use crate::style::Computed;
use crate::unit::Unit;
use crate::value::{Item, Values};
use renderer_base::Work;
use renderer_content::store::Store;
use std::sync::OnceLock;
use std::task::Poll;

/// `normal`, `light` and `dark`: whether each is among these.
fn named(items: &[Item]) -> [bool; 3] {
    static WORDS: OnceLock<[Option<Keyword>; 3]> = OnceLock::new();
    let find = |word| Grammar::get().keywords.find(word);
    let words = WORDS.get_or_init(|| ["normal", "light", "dark"].map(find));
    words.map(|word| word.is_some_and(|word| items.contains(&Item::Keyword(word))))
}

/// css-color-adjust-1 §2.2 The color-scheme Meta Tag and §2.3: which schemes the page says that it goes with, as `normal` then stands
/// for them, and whether the person asked for the dark one.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Schemes {
    pub light: bool,
    pub dark: bool,
    pub prefers_dark: bool,
}

impl Schemes {
    /// Whether a text that is a value of `color-scheme` names the light one and the dark one, or none where it is no value.
    pub fn read<U: Unit>(store: &Store, text: Text<'_, U>) -> Option<[bool; 2]> {
        let of = Property::of("color-scheme").map(Of::Property);
        let mut values = Values::default();
        let mut reader = ValueReader::new(of?, text.trimmed(0..text.end()));
        let work = &mut Work::new(u32::MAX);
        let Poll::Ready(sets) = reader.step(text, store, false, &mut values, work) else {
            return None;
        };
        let (_, value) = *sets?.first()?;
        let [_, light, dark] = named(values.get(value));
        Some([light, dark])
    }

    /// §2.3 "used color scheme": whether that of an element with this value of `color-scheme` is the dark one.
    pub fn is_dark(self, value: &Computed) -> bool {
        let [is_normal, light, dark] = named(value.items());
        let [light, dark] = match is_normal {
            true => [self.light, self.dark],
            false => [light, dark],
        };
        dark && (!light || self.prefers_dark)
    }
}
