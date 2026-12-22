//! Chromium net/spdy/http2_priority_dependencies.cc at 159.0.8154.112: the HTTP/2 priority fields of the streams a
//! session opens (RFC 7540 §5.3 Stream Priority). The streams form one chain, ordered by SPDY/3 priority and then
//! by creation: each depends exclusively on the newest stream of the same or a higher priority. The weight is the
//! priority mapped by Spdy3PriorityToHttp2Weight, for servers that read the weight as a SPDY/3 priority.

use std::collections::BTreeMap;

use crate::quiche::http2::core::spdy_protocol::{
    SpdyPriority, SpdyStreamId, V3_HIGHEST_PRIORITY, V3_LOWEST_PRIORITY,
    spdy3_priority_to_http2_weight,
};

/// A PRIORITY frame's fields for one stream, which the session sends in the order given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DependencyUpdate {
    pub id: SpdyStreamId,
    pub parent_stream_id: SpdyStreamId,
    pub weight: i32,
    pub exclusive: bool,
}

/// A stream's place in the chain: its priority's list, and its position in that list.
#[derive(Clone, Copy)]
struct Entry {
    id: SpdyStreamId,
    priority: SpdyPriority,
    position: u64,
}

/// Http2PriorityDependencies. Each priority's list maps a position, taken from one counter that only grows, to the
/// stream there, so a list is in creation order and a stream is found, removed or appended in logarithmic time,
/// as the std::list and its iterators give Chrome.
#[derive(Default)]
pub struct Http2PriorityDependencies {
    id_priority_lists: [BTreeMap<u64, SpdyStreamId>; V3_LOWEST_PRIORITY as usize + 1],
    entry_by_stream_id: BTreeMap<SpdyStreamId, Entry>,
    next_position: u64,
}

impl Http2PriorityDependencies {
    pub fn new() -> Self {
        Self::default()
    }

    /// OnStreamCreation: appends stream `id` at `priority` and returns its parent stream id, weight and exclusive
    /// flag. None, with nothing changed, when `id` is already in the chain.
    pub fn on_stream_creation(
        &mut self,
        id: SpdyStreamId,
        priority: SpdyPriority,
    ) -> Option<(SpdyStreamId, i32, bool)> {
        if self.entry_by_stream_id.contains_key(&id) {
            return None;
        }
        let weight = spdy3_priority_to_http2_weight(priority);
        // The parent is the lowest-priority stream whose priority is the same or higher.
        let parent_stream_id = self
            .priority_lower_bound(priority)
            .map_or(0, |parent| parent.id);
        self.append(id, priority);
        Some((parent_stream_id, weight, true))
    }

    /// OnStreamDestruction: removes stream `id` from the chain, if it is there.
    pub fn on_stream_destruction(&mut self, id: SpdyStreamId) {
        if let Some(entry) = self.entry_by_stream_id.remove(&id) {
            self.id_priority_lists[usize::from(entry.priority)].remove(&entry.position);
        }
    }

    /// OnStreamUpdate: moves stream `id` to the end of `new_priority`'s list and returns the PRIORITY frames that
    /// tell the server, in order: the stream's old child moving to its old parent, then the stream itself.
    pub fn on_stream_update(
        &mut self,
        id: SpdyStreamId,
        new_priority: SpdyPriority,
    ) -> Vec<DependencyUpdate> {
        let mut result = Vec::with_capacity(2);
        let Some(&curr) = self.entry_by_stream_id.get(&id) else {
            return result;
        };
        let old_priority = curr.priority;
        if old_priority == new_priority {
            return result;
        }

        let old_parent = self.parent_of_stream(id);
        let mut new_parent = self.priority_lower_bound(new_priority);

        // Moving `id` from MEDIUM to LOW, where HIGH = {other_id}, MEDIUM = {id} and LOW = {}, finds `id` itself
        // as the lower bound; then `id` keeps its parent.
        if new_parent.is_some_and(|parent| parent.id == id) {
            new_parent = old_parent;
        }

        if old_parent.map(|parent| parent.id) != new_parent.map(|parent| parent.id) {
            // `id`'s child, if any, moves to depend on `id`'s old parent.
            if let Some(old_child) = self.child_of_stream(id) {
                result.push(DependencyUpdate {
                    id: old_child.id,
                    parent_stream_id: old_parent.map_or(0, |parent| parent.id),
                    weight: spdy3_priority_to_http2_weight(old_child.priority),
                    exclusive: true,
                });
            }
            result.push(DependencyUpdate {
                id,
                parent_stream_id: new_parent.map_or(0, |parent| parent.id),
                weight: spdy3_priority_to_http2_weight(new_priority),
                exclusive: true,
            });
        }

        self.id_priority_lists[usize::from(old_priority)].remove(&curr.position);
        self.append(id, new_priority);
        result
    }

    fn append(&mut self, id: SpdyStreamId, priority: SpdyPriority) {
        let position = self.next_position;
        self.next_position += 1;
        self.id_priority_lists[usize::from(priority)].insert(position, id);
        self.entry_by_stream_id.insert(
            id,
            Entry {
                id,
                priority,
                position,
            },
        );
    }

    /// The last entry of `priority`'s list, or of the nearest higher priority's that is not empty.
    fn priority_lower_bound(&self, priority: SpdyPriority) -> Option<Entry> {
        (V3_HIGHEST_PRIORITY..=priority).rev().find_map(|i| {
            let (&position, &id) = self.id_priority_lists[usize::from(i)].last_key_value()?;
            Some(Entry {
                id,
                priority: i,
                position,
            })
        })
    }

    /// The stream just above `id` in the chain.
    fn parent_of_stream(&self, id: SpdyStreamId) -> Option<Entry> {
        let entry = self.entry_by_stream_id[&id];
        let list = &self.id_priority_lists[usize::from(entry.priority)];
        if let Some((&position, &parent)) = list.range(..entry.position).next_back() {
            return Some(Entry {
                id: parent,
                priority: entry.priority,
                position,
            });
        }
        // `id` heads its list, so its parent is the last entry of the next higher priority that has one.
        if entry.priority == V3_HIGHEST_PRIORITY {
            return None;
        }
        self.priority_lower_bound(entry.priority - 1)
    }

    /// The stream just below `id` in the chain.
    fn child_of_stream(&self, id: SpdyStreamId) -> Option<Entry> {
        let entry = self.entry_by_stream_id[&id];
        let list = &self.id_priority_lists[usize::from(entry.priority)];
        if let Some((&position, &child)) = list.range(entry.position + 1..).next() {
            return Some(Entry {
                id: child,
                priority: entry.priority,
                position,
            });
        }
        // `id` ends its list, so its child heads the next lower priority's list that is not empty.
        (entry.priority + 1..=V3_LOWEST_PRIORITY).find_map(|i| {
            let (&position, &child) = self.id_priority_lists[usize::from(i)].first_key_value()?;
            Some(Entry {
                id: child,
                priority: i,
                position,
            })
        })
    }
}
