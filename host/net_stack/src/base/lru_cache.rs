//! base::LRUCache (Chromium base/containers/lru_cache.h and lru_cache_internal.h at 159.0.8154.112) with a
//! maximum size: a map whose entries are also ordered by use, Get and Put making one the most recent, and Put
//! evicting the least recent once the map would grow past its maximum. kLRUCacheMemoryConsumer is disabled by
//! default, so the maximum is the one the owner gave.

use std::collections::BTreeMap;

#[derive(Clone)]
pub struct LruCache<K: Ord + Clone, V> {
    max_size: usize,
    /// Each entry's value and its place in the recency order, a larger stamp being more recent.
    index: BTreeMap<K, (u64, V)>,
    /// The keys by stamp: the recency list.
    ordering: BTreeMap<u64, K>,
    next_stamp: u64,
}

impl<K: Ord + Clone, V> LruCache<K, V> {
    pub fn new(max_size: usize) -> Self {
        Self {
            max_size,
            index: BTreeMap::new(),
            ordering: BTreeMap::new(),
            next_stamp: 0,
        }
    }

    pub fn size(&self) -> usize {
        debug_assert_eq!(self.index.len(), self.ordering.len());
        self.index.len()
    }

    pub fn max_size(&self) -> usize {
        self.max_size
    }

    fn stamp(&mut self) -> u64 {
        let s = self.next_stamp;
        self.next_stamp += 1;
        s
    }

    /// Get: the value under `key`, made the most recent.
    pub fn get(&mut self, key: &K) -> Option<&mut V> {
        let stamp = self.stamp();
        let (at, value) = self.index.get_mut(key)?;
        let moved = self
            .ordering
            .remove(at)
            .expect("an indexed key is in the recency list");
        debug_assert!(moved == *key);
        *at = stamp;
        self.ordering.insert(stamp, moved);
        Some(value)
    }

    /// Put: `value` under `key` as the most recent entry, replacing any there, the least recent evicted while
    /// the cache would exceed its maximum. None, inserting nothing, only when the maximum is zero.
    pub fn put(&mut self, key: K, value: V) -> Option<&mut V> {
        self.erase(&key);
        if self.max_size == 0 {
            return None;
        }
        self.shrink_to_size(self.max_size - 1);
        let stamp = self.stamp();
        self.ordering.insert(stamp, key.clone());
        let (_, v) = self.index.entry(key).or_insert((stamp, value));
        Some(v)
    }

    /// Peek: the value under `key`, leaving the recency order as it is.
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.index.get(key).map(|(_, value)| value)
    }

    /// Peek, for a value to be changed in place.
    pub fn peek_mut(&mut self, key: &K) -> Option<&mut V> {
        self.index.get_mut(key).map(|(_, value)| value)
    }

    /// Swap: exchanges the contents of the two caches, their maximum sizes included.
    pub fn swap(&mut self, other: &mut Self) {
        std::mem::swap(self, other);
    }

    /// The entries from begin() to end(): the most recent first.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&K, &V)> {
        self.ordering.values().rev().map(|key| {
            let (_, value) = &self.index[key];
            (key, value)
        })
    }

    /// Erase: the entry under `key`, if any.
    pub fn erase(&mut self, key: &K) {
        if let Some((at, _)) = self.index.remove(key) {
            self.ordering
                .remove(&at)
                .expect("an indexed key is in the recency list");
        }
    }

    /// ShrinkToSize: the least recent entries erased until at most `new_size` remain.
    pub fn shrink_to_size(&mut self, new_size: usize) {
        while self.size() > new_size {
            let (_, oldest) = self
                .ordering
                .pop_first()
                .expect("a non-empty cache has an oldest entry");
            self.index.remove(&oldest).expect("a listed key is indexed");
        }
    }

    /// Clear.
    pub fn clear(&mut self) {
        self.index.clear();
        self.ordering.clear();
    }

    /// Erases each entry for which `erase` answers true, leaving the order of the rest; the walk Chrome makes
    /// from begin() to end() with Erase, whose order no caller here depends on.
    pub fn erase_if(&mut self, mut erase: impl FnMut(&K, &mut V) -> bool) {
        let ordering = &mut self.ordering;
        self.index.retain(|k, (at, v)| {
            let gone = erase(k, v);
            if gone {
                ordering
                    .remove(at)
                    .expect("an indexed key is in the recency list");
            }
            !gone
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Get makes an entry the most recent, Put past the maximum evicts the least recent, and Put replaces an
    /// entry under the same key as the most recent.
    #[test]
    fn recency_and_eviction() {
        let mut c = LruCache::new(3);
        for k in [1, 2, 3] {
            c.put(k, k * 10);
        }
        assert_eq!(c.get(&1), Some(&mut 10));
        c.put(4, 40);
        assert_eq!(c.size(), 3);
        assert_eq!(c.get(&2), None, "2 was the least recent");
        c.put(3, 31);
        assert_eq!(c.size(), 3);
        c.put(5, 50);
        assert_eq!(
            c.get(&1),
            None,
            "1 was the least recent once 3 was replaced"
        );
        assert_eq!(c.get(&3), Some(&mut 31));
        assert_eq!(c.get(&4), Some(&mut 40));
        let order: Vec<_> = c.iter().map(|(k, _)| *k).collect();
        assert_eq!(order, [4, 3, 5], "begin() is the most recent");
        assert_eq!(c.peek(&5), Some(&50));
        assert_eq!(
            c.iter().next().map(|(k, _)| *k),
            Some(4),
            "Peek leaves the order"
        );
        let mut other = LruCache::new(7);
        other.put(9, 90);
        c.swap(&mut other);
        assert_eq!(
            (c.size(), c.max_size(), other.size(), other.max_size()),
            (1, 7, 3, 3)
        );
        c.swap(&mut other);
        c.erase_if(|k, _| *k == 4);
        assert_eq!((c.size(), c.get(&4)), (2, None));
        c.clear();
        assert_eq!(c.size(), 0);
    }

    /// A cache whose maximum is zero holds nothing.
    #[test]
    fn zero_max_size() {
        let mut c = LruCache::new(0);
        assert!(c.put(1, 1).is_none());
        assert_eq!(c.size(), 0);
    }
}
