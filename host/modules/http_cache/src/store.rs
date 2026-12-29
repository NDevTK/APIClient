//! What the cache keeps, in the machine's memory: so many bytes at most, of which those go first that were used longest ago, as in Chromium's
//! cache there (net/disk_cache/memory/mem_backend_impl.cc and mem_entry_impl.cc).

use crate::{Entry, Key, Vary};
use std::collections::{BTreeMap, HashMap};

/// The most of any machine, which has a fiftieth of its memory for it where that is less.
const MOST: u64 = 50 << 20;

pub(crate) struct Store {
    all: HashMap<Key, Kept>,
    /// The keys by when they were used last.
    order: BTreeMap<u64, Key>,
    last: u64,
    size: usize,
    most: usize,
}

struct Kept {
    entry: Entry,
    used: u64,
    size: usize,
}

/// How many bytes one is, with the key that it is under.
fn size(key: &Key, entry: &Entry) -> usize {
    let of = &entry.response;
    let headers = of.headers.iter();
    let headers = headers.map(|(name, value)| name.len() + value.len());
    let vary = match &entry.vary {
        Vary::None | Vary::Star => 0,
        Vary::Values(values) => values.iter().map(Vec::len).sum(),
    };
    key.0.len() + of.status_text.len() + headers.sum::<usize>() + vary + of.body.len()
}

impl Store {
    /// `memory`: how many bytes the machine has.
    pub fn new(memory: u64) -> Store {
        Store {
            all: HashMap::new(),
            order: BTreeMap::new(),
            last: 0,
            size: 0,
            most: MOST.min(memory / 50) as usize,
        }
    }

    pub fn get(&self, key: &Key) -> Option<&Entry> {
        self.all.get(key).map(|of| &of.entry)
    }

    /// It is used now, if it is there.
    pub fn uses(&mut self, key: &Key) {
        if let Some(of) = self.all.get_mut(key) {
            self.last += 1;
            let was = std::mem::replace(&mut of.used, self.last);
            let key = self.order.remove(&was).expect("it stands there");
            self.order.insert(self.last, key);
        }
    }

    pub fn remove(&mut self, key: &Key) {
        if let Some(of) = self.all.remove(key) {
            self.order.remove(&of.used);
            self.size -= of.size;
        }
    }

    /// Those go of whose keys this is true.
    pub fn removes(&mut self, is_its: impl Fn(&Key) -> bool) {
        let its: Vec<Key> = self.all.keys().filter(|key| is_its(key)).cloned().collect();
        its.iter().for_each(|key| self.remove(key));
    }

    /// Keeps it in the place of another, but not one that is more than an eighth of all.
    pub fn insert(&mut self, key: Key, entry: Entry) {
        self.remove(&key);
        let size = size(&key, &entry);
        if size > self.most / 8 {
            return;
        }
        self.last += 1;
        self.size += size;
        self.order.insert(self.last, key.clone());
        let kept = Kept {
            entry,
            used: self.last,
            size,
        };
        self.all.insert(key, kept);
        // A tenth more goes than has to, so that the next one has room.
        if self.size > self.most {
            while self.size > self.most - self.most / 10 {
                let (_, first) = self.order.first_key_value().expect("it is not empty");
                let first = first.clone();
                self.remove(&first);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Response;

    fn entry(length: usize) -> Entry {
        Entry {
            response: Response {
                status: 200,
                status_text: Vec::new(),
                http_1_1_or_later: true,
                headers: Vec::new(),
                body: vec![0; length],
            },
            request_time: 0,
            response_time: 0,
            vary: Vary::None,
        }
    }

    fn key(at: usize) -> Key {
        Key(format!("{at:04}"))
    }

    #[test]
    fn what_was_used_longest_ago_goes_first() {
        let mut store = Store::new(50 * 100_000);
        for at in 0..100 {
            store.insert(key(at), entry(996));
        }
        assert_eq!(store.size, 100_000);
        store.uses(&key(0));
        store.insert(key(100), entry(996));
        assert_eq!((store.size, store.all.len()), (90_000, 90));
        let is_there = |at| store.get(&key(at)).is_some();
        assert!(is_there(0) && !is_there(1) && !is_there(11) && is_there(12) && is_there(100));
        assert_eq!(store.order.len(), store.all.len());
    }

    #[test]
    fn none_is_more_than_a_part_of_all() {
        let mut store = Store::new(50 * 100_000);
        store.insert(key(0), entry(12_496));
        assert!(store.get(&key(0)).is_some());
        // What stood there is not what the server has now.
        store.insert(key(0), entry(12_497));
        assert!(store.get(&key(0)).is_none());
        assert_eq!(store.size, 0);
        assert_eq!(Store::new(16 << 30).most, 50 << 20);
    }
}
