//! Maps of what is derived, each held against a plain one, over worlds that fork, make records and lose them.

use renderer_heap::{Derived, Heap, Kind, Ref, Root, Value, World, record};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

record! {
    struct Node = 1 {
        small: u16,
        count: u32,
        next: Ref<Node>,
        wide: [Value],
    }
}

/// Counts its copies.
struct Counted(Arc<AtomicUsize>);

impl Clone for Counted {
    fn clone(&self) -> Self {
        self.0.fetch_add(1, Relaxed);
        Counted(self.0.clone())
    }
}

#[test]
fn a_side_pays_for_what_it_changes() {
    let heap = Heap::new(&[Kind::of::<Node>()]);
    let mut world = World::new(&heap);
    let copies = Arc::new(AtomicUsize::new(0));
    let mut map = Derived::<Node, Counted>::default();
    let records: Vec<_> = (0..5000).map(|_| world.mem.make::<Node>(1).0).collect();
    for r in &records {
        map.entry(*r, || Counted(copies.clone()));
    }
    assert_eq!(
        copies.load(Relaxed),
        0,
        "nothing is copied for the only holder"
    );
    let other = map.clone();
    *map.entry(records[2500], || unreachable!()) = Counted(copies.clone());
    map.remove(records[2501]);
    map.keep(|r, _| r != records[2502]);
    /* A record of three places: 64 places hold no more than 22. */
    assert!(
        copies.load(Relaxed) <= 2 * 22,
        "{} copies",
        copies.load(Relaxed)
    );
    assert!(records.iter().all(|r| other.get(*r).is_some()));
}

/// A world's side: its map, and what it must hold.
#[derive(Clone, Default)]
struct Side {
    map: Derived<Node, String>,
    model: HashMap<Ref<Node>, String>,
}

impl Side {
    fn check(&self, records: &[Ref<Node>]) {
        for r in records {
            assert_eq!(self.map.get(*r), self.model.get(r), "{r:?}");
        }
        assert_eq!(self.map.is_empty(), self.model.is_empty());
    }
}

fn next(random: &mut u64) -> usize {
    *random = random
        .wrapping_mul(0x5851_F42D_4C95_7F2D)
        .wrapping_add(0x1405_7B7E_F767_814F);
    (*random >> 33) as usize
}

#[test]
fn as_a_plain_map() {
    let mut random = 7;
    let heap = Heap::new(&[Kind::of::<Node>()]);
    let mut world = World::new(&heap);
    let mut side = Side::default();
    let mut asleep: Option<(Root, Side)> = None;
    let mut records = vec![Ref::NONE];
    for step in 0..if cfg!(miri) { 300 } else { 20_000 } {
        let r = records[next(&mut random) % records.len()];
        match next(&mut random) % 64 {
            0..=20 => {
                /* The list that the anchor names keeps every other record alive. */
                let first = world.anchor::<Node>();
                let (made, node) = world.mem.make::<Node>(next(&mut random) % 9);
                node.next = first;
                if step % 2 == 0 {
                    world.set_anchor(made);
                }
                records.push(made);
            }
            21..=50 => {
                let text = step.to_string();
                *side.map.entry(r, String::new) = text.clone();
                side.model.insert(r, text);
            }
            51..=53 => {
                side.map.remove(r);
                side.model.remove(&r);
            }
            54..=60 => {
                let entry = side.map.entry(r, || "new".into());
                entry.push('.');
                side.model
                    .entry(r)
                    .or_insert_with(|| "new".into())
                    .push('.');
            }
            61 => {
                world.collect();
                side.map.sweep(&world.mem);
                side.model.retain(|r, _| world.mem.stands(*r));
            }
            62 => {
                let salt = next(&mut random);
                let odd = |text: &String| text.len() % 2 == salt % 2;
                side.map.keep(|_, text| odd(text));
                side.model.retain(|_, text| odd(text));
            }
            _ => {
                let root = world.fork();
                let before = asleep.replace((root, side.clone()));
                if let Some((root, other)) = before.filter(|_| next(&mut random) & 1 == 0) {
                    drop(world.switch(root));
                    side = other;
                }
            }
        }
        if step % 97 == 0 {
            side.check(&records);
            if let Some((_, other)) = &asleep {
                other.check(&records);
            }
        }
    }
    assert!(records.len() > 80);
}
