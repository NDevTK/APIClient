//! The browser's own sheet, read once in each thread that asks.

use crate::grammar::Grammar;
use crate::keywords::kw;
use crate::pseudo::Element;
use crate::selector::Simple;
use crate::sheet::{Reader, Sheet};
use crate::value::Item;
use renderer_base::Work;
use renderer_content::store::Store;
use std::sync::Arc;
use std::task::Poll;

const TEXT: &str = include_str!("browser.css");

/// The sheet with the names of the store.
pub fn read(store: &Store) -> Arc<Sheet> {
    let mut reader = Reader::new(false);
    match reader.step(TEXT.as_bytes(), store, &mut Work::new(u32::MAX)) {
        Poll::Ready(mut sheet) => {
            // HTML §15.3.8 has a value for `th` that no page can write: centred, unless what is around says something else. The text has
            // the one `justify` of the sheet in its place.
            let justify = Grammar::get().keywords.find("justify").map(Item::Keyword);
            let mut items = sheet.values.items.iter_mut();
            let item = items.find(|item| Some(**item) == justify);
            *item.expect("it is in the text") = Item::Keyword(kw::INTERNAL_CENTER);
            // Of its pseudo-elements that have no standard's name, those that no page can name either.
            let named = [
                ("-webkit-alt-text", Element::AltText),
                ("-webkit-broken-image", Element::BrokenImage),
                ("-webkit-date-parts", Element::DateParts),
                ("-webkit-default-summary", Element::DefaultSummary),
                ("-webkit-optgroup-label", Element::OptgroupLabel),
            ];
            let named = named.map(|(name, element)| (store.name(name).0, element));
            for part in &mut sheet.selectors.parts {
                if let Simple::Element(element @ Element::Webkit, name) = part
                    && let Some((_, own)) = named.iter().find(|(own, _)| own == name)
                {
                    (*element, *name) = (*own, 0);
                }
            }
            Arc::new(sheet)
        }
        Poll::Pending => unreachable!("the text is short"),
    }
}
