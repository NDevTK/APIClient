//! HTML §12 Web storage as the zone keeps it: the local storage of each origin, and the session storage that each has in a tab (§12.2.3 The
//! localStorage getter, §12.2.2 The sessionStorage getter). A page finds what stands here as it opens and says what it wrote; which
//! origin's it is, the zone's record of the page says. The local ones stand in the profile too (local_storage.rs).

use std::collections::BTreeMap;

use apiclient_messages::visit::Item;
use apiclient_messages::{List, Str};

/// Chrome's `kPerStorageAreaQuota`, in units (renderer/web/src/storage.rs). A page that writes more is told so by its renderer, so
/// what is beyond it here comes from none of ours.
const MOST: usize = 5 << 20;

#[derive(Clone, Default)]
struct Items {
    of: BTreeMap<String, String>,
    /// The units of all keys and values.
    size: usize,
}

/// The items of each origin, by how it is serialized: those of all local storage, or those of the session storage of a tab.
#[derive(Clone, Default)]
pub struct StorageAreas {
    all: BTreeMap<String, Items>,
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

impl StorageAreas {
    /// The items of an origin, for a page that opens.
    pub fn items(&self, origin: &str) -> List<Item, { 1 << 20 }> {
        let items = self.all.get(origin);
        let items = items.into_iter().flat_map(|items| &items.of);
        let all = items.filter_map(|(key, value)| {
            Some(Item {
                key: Str::new(key)?,
                value: Str::new(value)?,
            })
        });
        List::new(all.take(1 << 20).collect()).expect("no more were taken")
    }

    /// Each item of an origin with its value, in the order of their keys.
    pub fn each(&self, origin: &str) -> impl Iterator<Item = (&str, &str)> {
        let items = self.all.get(origin).into_iter().flat_map(|of| &of.of);
        items.map(|(key, value)| (&key[..], &value[..]))
    }

    pub fn item(&self, origin: &str, key: &str) -> Option<&str> {
        self.all.get(origin)?.of.get(key).map(|value| &value[..])
    }

    /// All goes that the origins have of which this is true.
    pub fn removes(&mut self, is_its: &dyn Fn(&str) -> bool) {
        self.all.retain(|origin, _| !is_its(origin));
    }

    /// A page of the origin wrote an item, took it away where there is no value, or took all away where there is no key. Whether it stands.
    pub fn stored(&mut self, origin: &str, (key, value): (Option<&str>, Option<&str>)) -> bool {
        let all = &mut self.all;
        let Some(key) = key else {
            all.remove(origin);
            return true;
        };
        let items = all.entry(origin.to_owned()).or_default();
        let is = value.map_or(0, |value| units(key) + units(value));
        let was = items.of.get(key).map_or(0, |was| units(key) + units(was));
        let size = items.size - was + is;
        if size > MOST {
            return false;
        }
        items.size = size;
        match value {
            Some(value) => items.of.insert(key.to_owned(), value.to_owned()),
            None => items.of.remove(key),
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(storage: &StorageAreas, origin: &str) -> Vec<(String, String)> {
        let items = storage.items(origin);
        let text = |of: &Str<_>| of.to_string();
        items
            .iter()
            .map(|of| (text(&of.key), text(&of.value)))
            .collect()
    }

    #[test]
    fn an_origin_has_what_its_pages_left() {
        let mut storage = StorageAreas::default();
        let (a, b) = ("https://a.test", "https://b.test");
        storage.stored(a, (Some("k"), Some("1")));
        storage.stored(a, (Some("k"), Some("2")));
        storage.stored(a, (Some("gone"), Some("4")));
        storage.stored(a, (Some("gone"), None));
        assert_eq!(all(&storage, a), [("k".to_owned(), "2".to_owned())]);
        assert_eq!(all(&storage, b), []);
        storage.stored(a, (None, None));
        assert_eq!(all(&storage, a), []);
    }

    #[test]
    fn no_area_grows_beyond_its_quota() {
        let mut storage = StorageAreas::default();
        let half = "a".repeat(MOST / 2);
        for key in ["a", "b"] {
            storage.stored("o", (Some(key), Some(&half)));
        }
        assert_eq!(all(&storage, "o").len(), 1);
        storage.stored("o", (Some("a"), None));
        storage.stored("o", (Some("b"), Some(&half)));
        assert_eq!(all(&storage, "o")[0].0, "b");
    }
}
