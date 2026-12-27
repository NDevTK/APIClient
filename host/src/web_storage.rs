//! HTML §12 Web storage as the zone keeps it: the local storage of each origin, and the session storage that each has in the
//! person's one traversable (§12.2.3 The localStorage getter, §12.2.2 The sessionStorage getter). A page finds what stands here as
//! it opens and says what it wrote; which origin's it is, the zone's record of the page says.
//!
//! Residual. Not covered: the profile, so what a page left is gone with the session, as persistent cookies are (profile.rs). The
//! next diff keeps both there. Absence shows as a page that greets the person as a new one at each start, where Chrome's does not.

use std::collections::BTreeMap;

use apiclient_messages::visit::{Area, Item};
use apiclient_messages::{List, Str};

/// Chrome's `kPerStorageAreaQuota`, in units (renderer/web/src/storage.rs). A page that writes more is told so by its renderer, so
/// what is beyond it here comes from none of ours.
const MOST: usize = 5 << 20;

#[derive(Default)]
struct Items {
    of: BTreeMap<String, String>,
    /// The units of all keys and values.
    size: usize,
}

#[derive(Default)]
pub struct WebStorage {
    /// By the serialized origin.
    local: BTreeMap<String, Items>,
    session: BTreeMap<String, Items>,
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

impl WebStorage {
    fn area(&mut self, area: &Area) -> &mut BTreeMap<String, Items> {
        match area {
            Area::Local => &mut self.local,
            Area::Session => &mut self.session,
        }
    }

    /// The items of an origin's area, for a page that opens.
    pub fn items(&mut self, area: &Area, origin: &str) -> List<Item, { 1 << 20 }> {
        let items = self.area(area).get(origin);
        let items = items.into_iter().flat_map(|items| &items.of);
        let all = items.filter_map(|(key, value)| {
            Some(Item {
                key: Str::new(key)?,
                value: Str::new(value)?,
            })
        });
        List::new(all.take(1 << 20).collect()).expect("no more were taken")
    }

    /// A page of the origin wrote an item, took it away where there is no value, or took all away where there is no key.
    pub fn stored(&mut self, area: &Area, origin: &str, key: Option<&str>, value: Option<&str>) {
        let all = self.area(area);
        let Some(key) = key else {
            all.remove(origin);
            return;
        };
        let items = all.entry(origin.to_owned()).or_default();
        let is = value.map_or(0, |value| units(key) + units(value));
        let was = items.of.get(key).map_or(0, |was| units(key) + units(was));
        let size = items.size - was + is;
        if size > MOST {
            return;
        }
        items.size = size;
        match value {
            Some(value) => items.of.insert(key.to_owned(), value.to_owned()),
            None => items.of.remove(key),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(storage: &mut WebStorage, area: &Area, origin: &str) -> Vec<(String, String)> {
        let items = storage.items(area, origin);
        let text = |of: &Str<_>| of.to_string();
        items
            .iter()
            .map(|of| (text(&of.key), text(&of.value)))
            .collect()
    }

    #[test]
    fn an_origin_has_what_its_pages_left() {
        let mut storage = WebStorage::default();
        let (a, b) = ("https://a.test", "https://b.test");
        storage.stored(&Area::Local, a, Some("k"), Some("1"));
        storage.stored(&Area::Local, a, Some("k"), Some("2"));
        storage.stored(&Area::Session, a, Some("s"), Some("3"));
        storage.stored(&Area::Local, a, Some("gone"), Some("4"));
        storage.stored(&Area::Local, a, Some("gone"), None);
        let item = |key: &str, value: &str| vec![(key.to_owned(), value.to_owned())];
        assert_eq!(all(&mut storage, &Area::Local, a), item("k", "2"));
        assert_eq!(all(&mut storage, &Area::Session, a), item("s", "3"));
        assert_eq!(all(&mut storage, &Area::Local, b), []);
        storage.stored(&Area::Local, a, None, None);
        assert_eq!(all(&mut storage, &Area::Local, a), []);
        assert_eq!(all(&mut storage, &Area::Session, a), item("s", "3"));
    }

    #[test]
    fn no_area_grows_beyond_its_quota() {
        let mut storage = WebStorage::default();
        let half = "a".repeat(MOST / 2);
        for key in ["a", "b"] {
            storage.stored(&Area::Local, "o", Some(key), Some(&half));
        }
        assert_eq!(all(&mut storage, &Area::Local, "o").len(), 1);
        storage.stored(&Area::Local, "o", Some("a"), None);
        storage.stored(&Area::Local, "o", Some("b"), Some(&half));
        assert_eq!(all(&mut storage, &Area::Local, "o")[0].0, "b");
    }
}
