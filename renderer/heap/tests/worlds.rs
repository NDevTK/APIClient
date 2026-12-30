//! Random programs over many worlds, each held against a plain model that copies everything at a fork. The model knows no
//! block, no table and no window, so what the heap shares, copies, remembers or reclaims wrongly shows as a difference.

use renderer_heap::{Heap, Item, Kind, List, Mem, Ref, Root, Value, World, record};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

record! {
    struct Node = 1 {
        small: u16,
        count: u32,
        left: Value,
        right: Value,
        list: List,
    }
}
record! {
    struct Wide = 2 {
        small: u16,
        count: u32,
        cells: [Value],
    }
}

const NODE: u64 = 1;
const WIDE: u64 = 2;
const LISTS: u64 = 3;
/// So many that their record fills its block.
const GLOBALS: usize = 30;

/// Miri runs few steps, over smaller chunks and caches (`cfg!(miri)` in the crate): it asks whether each is sound.
const fn sized(all: usize, under_miri: usize) -> usize {
    if cfg!(miri) { under_miri } else { all }
}

#[derive(Clone, Default, PartialEq, Debug)]
struct Plain {
    count: u32,
    cells: Vec<Value>,
    list: Vec<Value>,
}

#[derive(Clone, Default)]
struct Model {
    records: HashMap<Value, Plain>,
    frames: Vec<Vec<Value>>,
    globals: Value,
    /// The frames of the agents that do not run, in the place of the one that does none.
    others: Vec<Vec<Vec<Value>>>,
}

/// SplitMix64.
struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn node(v: Value) -> Option<Ref<Node>> {
    v.as_handle::<NODE, Node>()
}
fn wide(v: Value) -> Option<Ref<Wide>> {
    v.as_handle::<WIDE, Wide>()
}

fn heap() -> Arc<Heap> {
    Heap::new(&[Kind::of::<Node>(), Kind::of::<Wide>()], 1 << 32)
}

fn begin(world: &mut World) -> Model {
    let (r, _) = world.mem.make::<Wide>(GLOBALS);
    world.set_anchor(r);
    let mut model = Model {
        globals: Value::handle::<WIDE, _>(r),
        ..Model::default()
    };
    model.records.insert(
        model.globals,
        Plain {
            count: 0,
            cells: vec![Value::HOLE; GLOBALS],
            list: Vec::new(),
        },
    );
    model
}

fn read(world: &World, v: Value) -> Plain {
    if let Some(r) = node(v) {
        let n = world.mem.get(r);
        let list = *n.list;
        return Plain {
            count: n.count,
            cells: vec![n.left, n.right],
            list: (0..list.len())
                .map(|i| list.get(&world.mem, i).expect("inside"))
                .collect(),
        };
    }
    let w = world.mem.get(wide(v).expect("a record of the test"));
    Plain {
        count: w.count,
        cells: w.cells.to_vec(),
        list: Vec::new(),
    }
}

/// Walks both from what the world holds and compares every record and cell met. The records not met are dead, so the
/// model forgets them. The stack is compared as far as the running frame, and the rest as it is returned to.
fn check(world: &mut World, model: &mut Model) {
    if let Some(frame) = model.frames.last() {
        assert_eq!(world.stack.size(), frame.len() + 1);
        assert_eq!(world.stack.frame()[1..=frame.len()], frame[..]);
    }
    let stacks = model.others.iter().chain([&model.frames]);
    let mut left: Vec<Value> = stacks.flatten().flatten().copied().collect();
    left.push(model.globals);
    let mut met = HashMap::new();
    while let Some(v) = left.pop() {
        if (node(v).is_none() && wide(v).is_none()) || met.contains_key(&v) {
            continue;
        }
        let plain = model
            .records
            .remove(&v)
            .expect("a live record names one that was never made");
        assert_eq!(read(world, v), plain, "of {v:?}");
        left.extend(plain.cells.iter().chain(&plain.list));
        met.insert(v, plain);
    }
    model.records = met;
}

/// A value the world holds: a number, or a record out of the running frame, the globals or a record they name.
fn some_value(world: &mut World, model: &Model, random: &mut Random) -> Value {
    if random.below(4) == 0 {
        return Value::int(random.next() as i32);
    }
    let frame = model.frames.last().map_or(&[][..], |f| &f[..]);
    let globals = &model.records[&model.globals].cells;
    let mut v = match random.below(GLOBALS + frame.len()) {
        i if i < GLOBALS => globals[i],
        i => world.stack.frame()[1 + i - GLOBALS],
    };
    for _ in 0..random.below(3) {
        if let Some(plain) = model.records.get(&v) {
            let i = random.below(plain.cells.len() + plain.list.len().min(3));
            let next = plain.cells.iter().chain(&plain.list).nth(i);
            let next = *next.expect("inside of both");
            if model.records.contains_key(&next) {
                v = next;
            }
        }
    }
    v
}

fn step(world: &mut World, model: &mut Model, random: &mut Random) {
    match random.below(13) {
        // Another agent goes on, with the frames that it had.
        12 => {
            let agent = world.stack.agent() as usize;
            let to = random.below(model.others.len().max(1) + usize::from(model.others.len() < 3));
            model
                .others
                .resize(model.others.len().max(to + 1).max(agent + 1), Vec::new());
            model.others[agent] = std::mem::take(&mut model.frames);
            model.frames = std::mem::take(&mut model.others[to]);
            let World { mem, stack, .. } = world;
            stack.turn_to(mem, to as u32);
            let size = model.frames.last().map_or(0, |frame| frame.len() + 1);
            assert_eq!((stack.agent(), stack.size()), (to as u32, size));
            assert!(!stack.is_deep(), "no stack here has so many frames");
            for (other, frames) in model.others.iter().enumerate().filter(|of| of.0 != to) {
                let size = frames.last().map_or(0, |frame| frame.len() + 1);
                assert_eq!(stack.size_of(mem, other as u32), size);
            }
        }
        0..=2 => {
            let value = some_value(world, model, random);
            let count = random.next() as u32;
            let made = if random.below(2) == 0 {
                let (r, n) = world.mem.make::<Node>(0);
                (n.count, n.left) = (count, value);
                let v = Value::handle::<NODE, _>(r);
                model.records.insert(
                    v,
                    Plain {
                        count,
                        cells: vec![value, Value::HOLE],
                        list: vec![],
                    },
                );
                v
            } else {
                let len = 1 + random.below(20);
                let (r, w) = world.mem.make::<Wide>(len);
                (w.count, w.cells[len - 1]) = (count, value);
                let mut cells = vec![Value::HOLE; len];
                cells[len - 1] = value;
                let v = Value::handle::<WIDE, _>(r);
                model.records.insert(
                    v,
                    Plain {
                        count,
                        cells,
                        list: vec![],
                    },
                );
                v
            };
            if let (0..=1, Some(frame)) = (random.below(5), model.frames.last_mut()) {
                frame[0] = made;
                world.stack.frame()[1] = made;
                return;
            }
            let i = random.below(GLOBALS);
            world
                .mem
                .edit(wide(model.globals).expect("the globals"))
                .cells[i] = made;
            model
                .records
                .get_mut(&model.globals)
                .expect("the globals")
                .cells[i] = made;
        }
        3..=5 => {
            let (at, value) = (
                some_value(world, model, random),
                some_value(world, model, random),
            );
            let Some(plain) = model.records.get_mut(&at) else {
                return;
            };
            let i = random.below(plain.cells.len());
            plain.cells[i] = value;
            plain.count += 1;
            if let Some(r) = node(at) {
                let n = world.mem.edit(r);
                n.count += 1;
                *(if i == 0 { &mut n.left } else { &mut n.right }) = value;
            } else {
                let w = world.mem.edit(wide(at).expect("one of two"));
                w.count += 1;
                w.cells[i] = value;
            }
        }
        6..=7 => {
            let at = some_value(world, model, random);
            let Some(r) = node(at) else { return };
            // A list of numbers alone would hide what a trace loses.
            let named: Vec<Value> = (0..4).map(|_| some_value(world, model, random)).collect();
            let plain = model.records.get_mut(&at).expect("made");
            let mem = &mut world.mem;
            for _ in 0..1 + random.below(50) {
                let value = match random.below(8) {
                    i if i < named.len() => named[i],
                    _ => Value::int(random.next() as i32),
                };
                let list = std::mem::take(&mut mem.edit(r).list);
                let len = plain.list.len();
                // So many that the run lets go of a block at some, and of none at others.
                let some = |random: &mut Random| match random.below(4) {
                    0 => random.below(70),
                    _ => random.below(4),
                };
                let list = match random.below(12) {
                    0..=2 if len > 0 => {
                        let i = random.below(len);
                        plain.list[i] = value;
                        list.set(mem, i as u32, value);
                        list
                    }
                    3..=4 => {
                        let count = some(random).min(len);
                        plain.list.drain(..count);
                        list.without_first(mem, count as u32)
                    }
                    5 => {
                        let at = random.below(len.min(9) + 1);
                        let count = some(random).min(len - at);
                        plain.list.drain(at..at + count);
                        list.closed(mem, at as u32, count as u32)
                    }
                    6 => {
                        let (at, count) = (random.below(len.min(9) + 1), some(random));
                        plain.list.splice(at..at, vec![value; count]);
                        let list = list.opened(mem, at as u32, count as u32);
                        (0..count).for_each(|i| list.set(mem, (at + i) as u32, value));
                        list
                    }
                    7 if random.below(4) == 0 => {
                        let len = random.below(len + 1);
                        plain.list.truncate(len);
                        list.cut(mem, len as u32)
                    }
                    _ => {
                        plain.list.push(value);
                        list.push(mem, value)
                    }
                };
                mem.edit(r).list = list;
            }
        }
        8..=9 => {
            let size = 4 + random.below(100);
            let from = model
                .frames
                .last()
                .map_or(vec![], |f| f[..2.min(f.len())].to_vec());
            let World { mem, stack, .. } = world;
            stack.push(
                mem,
                1 + size,
                Value::HOLE,
                usize::from(!from.is_empty()),
                from.len(),
                2,
            );
            let mut frame = vec![Value::HOLE; size];
            frame[1..1 + from.len()].copy_from_slice(&from);
            model.frames.push(frame);
        }
        10 if !model.frames.is_empty() => {
            world.stack.pop(&world.mem);
            model.frames.pop();
            if let Some(frame) = model.frames.last() {
                assert_eq!(world.stack.frame()[1..=frame.len()], frame[..]);
            }
        }
        _ if !model.frames.is_empty() => {
            let value = some_value(world, model, random);
            let frame = model.frames.last_mut().expect("a frame");
            let i = random.below(frame.len());
            frame[i] = value;
            world.stack.frame()[1 + i] = value;
        }
        _ => {}
    }
}

fn run(seed: u64, steps: usize, most: usize) {
    let heap = heap();
    let empty = heap.held();
    let mut random = Random(seed);
    let mut world = World::new(&heap);
    let mut model = begin(&mut world);
    for _ in 0..random.below(sized(300, 20)) {
        step(&mut world, &mut model, &mut random);
    }
    // The baseline of the parks, which every other world leaves here.
    let next = world.fork();
    let mut baseline = world.switch(next);
    let mut others: Vec<(Root, Model)> = Vec::new();
    for _ in 0..steps {
        match random.below(60) {
            12..=13 if !others.is_empty() => {
                let i = random.below(others.len());
                let (root, other) = others.swap_remove(i);
                let parked = root.park(&baseline);
                drop(root);
                let was = world.switch(baseline);
                let root = world.resume(&parked);
                baseline = world.switch(was);
                assert!(root.park(&baseline) == parked, "a park resumed is the same");
                others.push((root, other));
            }
            0..=1 if others.len() < most => others.push((world.fork(), model.clone())),
            14..=16 if !others.is_empty() && others.len() < most => {
                let (root, other) = &others[random.below(others.len())];
                if let Some(root) = root.beside() {
                    others.push((root, other.clone()));
                }
            }
            2..=7 if !others.is_empty() => {
                let i = random.below(others.len());
                let (root, other) = others.swap_remove(i);
                others.push((world.switch(root), std::mem::replace(&mut model, other)));
                check(&mut world, &mut model);
            }
            8 if !others.is_empty() => {
                let i = random.below(others.len());
                others.swap_remove(i);
            }
            9..=10 => {
                check(&mut world, &mut model);
                world.collect();
                check(&mut world, &mut model);
            }
            11 => {
                check(&mut world, &mut model);
                world.collect_all();
                check(&mut world, &mut model);
            }
            _ => step(&mut world, &mut model, &mut random),
        }
    }
    for (root, other) in others {
        world.switch(root);
        model = other;
        check(&mut world, &mut model);
    }
    drop((world, baseline));
    assert_eq!(heap.held(), empty, "units left after every world is gone");
}

/// `SEEDS=60..3000` has it run others than each build does.
#[test]
fn random_worlds_equal_a_model_that_copies_everything() {
    let seeds = std::env::var("SEEDS").map_or(0..sized(60, 3), |of| {
        let (from, to) = of.split_once("..").expect("a range");
        from.parse().expect("a number")..to.parse().expect("a number")
    });
    for seed in seeds {
        run(seed as u64, sized(3000, 60), 1 + seed % 12);
    }
}

const DEPTH: i32 = sized(5000, 40) as i32;

#[test]
fn a_deep_stack_returns_to_what_every_frame_held() {
    let heap = heap();
    let mut world = World::new(&heap);
    let World { mem, stack, .. } = &mut world;
    for depth in 0..DEPTH {
        stack.push(
            mem,
            10,
            Value::HOLE,
            if depth == 0 { 0 } else { 3 },
            usize::from(depth != 0),
            3,
        );
        stack.frame()[3] = Value::int(-depth);
        stack.frame()[5] = Value::int(depth);
    }
    let mut other = Some(world.fork());
    loop {
        for depth in (0..DEPTH).rev() {
            assert_eq!(world.stack.frame()[5], Value::int(depth));
            assert_eq!(world.stack.frame()[3], Value::int(-depth));
            world.stack.pop(&world.mem);
        }
        assert_eq!(world.stack.size(), 0);
        let Some(root) = other.take() else { return };
        world.switch(root);
    }
}

#[test]
fn a_write_replaces_the_address_a_read_remembered() {
    let heap = heap();
    let mut world = World::new(&heap);
    let (r, n) = world.mem.make::<Node>(0);
    n.count = 1;
    world.set_anchor(r);
    let other = world.fork();
    assert_eq!(world.mem.get(r).count, 1);
    world.mem.edit(r).count = 2;
    assert_eq!(world.mem.get(r).count, 2, "the read after the copy");
    let one = world.switch(other);
    assert_eq!(world.mem.get(r).count, 1);
    world.mem.edit(r).count = 3;
    world.switch(one);
    assert_eq!(world.mem.get(r).count, 2);
}

#[test]
#[should_panic(expected = "names a record of kind 0")]
fn a_reclaimed_record_is_not_read() {
    let heap = heap();
    let mut world = World::new(&heap);
    let (dead, _) = world.mem.make::<Node>(0);
    world.collect();
    world.mem.get(dead);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "names a record of kind 0")]
fn a_handle_of_a_sister_world_is_not_read() {
    let heap = heap();
    let mut world = World::new(&heap);
    world.mem.make::<Node>(0);
    let sister = world.fork();
    let (r, _) = world.mem.make::<Node>(0);
    world.switch(sister);
    world.mem.make::<Node>(0);
    world.mem.get(r);
}

record! {
    struct Lists = 3 {
        gap: u16,
        gap2: u32,
        bytes: List<u8>,
        halves: List<u16>,
        words: List<u32>,
        values: List,
        longs: List<u64>,
    }
}

/// The field of `Lists` that a type of items has.
trait Field: Item + PartialEq + std::fmt::Debug {
    fn of(random: u64) -> Self;
    fn field(lists: &mut Lists) -> &mut List<Self>;
}
macro_rules! fields {
    ($($t:ty, $field:ident, $of:expr;)*) => { $(
        impl Field for $t {
            fn of(random: u64) -> $t { $of(random) }
            fn field(lists: &mut Lists) -> &mut List<$t> { &mut lists.$field }
        }
    )* };
}
fields! {
    u8, bytes, |v| v as u8;
    u16, halves, |v| v as u16;
    u32, words, |v| v as u32;
    Value, values, |v| Value::int(v as i32);
}

/// Lists against vectors, in two worlds that change them in turn, through traces and forks.
fn lists_equal_vectors<T: Field>(seed: u64) {
    lists_equal_vectors_with::<T>(seed, |_, list, _, _| list);
}

/// Lets go of some of the first items, or has others before them, in the list and in the vector.
type Shift<T> = fn(&mut Mem, List<T>, &mut Random, &mut Vec<T>) -> List<T>;

/// The same, with a change of its own at the front.
fn lists_equal_vectors_with<T: Field>(seed: u64, shift: Shift<T>) {
    let heap = Heap::new(&[Kind::of::<Lists>()], 1 << 32);
    let mut random = Random(seed);
    let mut world = World::new(&heap);
    let (owner, _) = world.mem.make::<Lists>(0);
    world.set_anchor(owner);
    let mut plain: Vec<T> = Vec::new();
    let mut other: Option<(Root, Vec<T>)> = None;
    for turn in 0..sized(4000, 80) {
        let mem = &mut world.mem;
        let mut list = std::mem::take(T::field(mem.edit(owner)));
        match random.below(41) {
            0..=24 => {
                let item = T::of(random.next());
                list = list.push(mem, item);
                plain.push(item);
            }
            25..=33 if !plain.is_empty() => {
                let (i, item) = (random.below(plain.len()), T::of(random.next()));
                list.set(mem, i as u32, item);
                plain[i] = item;
            }
            34 => {
                let len = random.below(plain.len() + 1);
                list = list.cut(mem, len as u32);
                plain.truncate(len);
            }
            40 => {
                list = shift(mem, list, &mut random, &mut plain);
            }
            36 => {
                let more: Vec<T> = (0..random.below(100))
                    .map(|_| T::of(random.next()))
                    .collect();
                list = list.extend(mem, more.iter().copied());
                plain.extend(more);
            }
            _ => {}
        }
        *T::field(world.mem.edit(owner)) = list;
        match random.below(40) {
            0 => world.collect_all(),
            1 => other = Some((world.fork(), plain.clone())),
            2..=4 => {
                if let Some((root, theirs)) = other.take() {
                    other = Some((world.switch(root), std::mem::replace(&mut plain, theirs)));
                }
            }
            _ => {}
        }
        let list = **T::field(world.mem.edit(owner));
        if turn % sized(50, 20) == 0 {
            assert_eq!(list.len() as usize, plain.len());
            assert_eq!(list.get(&world.mem, list.len()), None);
            let read: Vec<T> = (0..list.len())
                .filter_map(|i| list.get(&world.mem, i))
                .collect();
            assert_eq!(read, plain);
            let from = random.below(plain.len() + 1);
            let to = from + random.below(plain.len() - from + 1);
            let mut part = Vec::new();
            list.each(&world.mem, from as u32..to as u32, |item| part.push(item));
            assert_eq!(part, plain[from..to]);
        }
    }
}

#[test]
fn lists_equal_plain_vectors() {
    for seed in 0..sized(20, 1) as u64 {
        lists_equal_vectors::<u8>(seed);
        lists_equal_vectors::<u16>(seed);
        lists_equal_vectors::<u32>(seed);
        lists_equal_vectors::<Value>(seed);
    }
}

/// Values are taken out of the middle of a list, and others are put there.
#[test]
fn a_list_is_opened_and_closed() {
    let heap = Heap::new(&[Kind::of::<Lists>()], 1 << 32);
    let mut random = Random(7);
    let mut world = World::new(&heap);
    let (mut list, mut plain) = (List::default(), Vec::new());
    for i in 0..sized(20_000, 100) as i32 {
        let at = random.below(plain.len() + 1);
        let count = random.below(6);
        if random.below(2) == 0 {
            list = list.opened(&mut world.mem, at as u32, count as u32);
            plain.splice(at..at, vec![Value::HOLE; count]);
            if count > 0 {
                list.set(&mut world.mem, at as u32, Value::int(i));
                plain[at] = Value::int(i);
            }
        } else {
            let count = count.min(plain.len() - at);
            list = list.closed(&mut world.mem, at as u32, count as u32);
            plain.drain(at..at + count);
        }
        let read: Vec<Value> = list.iter(&world.mem).collect();
        assert_eq!(read, plain);
    }
}

/// A list that is a queue at both ends: its first values go one by one or many at once, and others come before them.
#[test]
fn a_list_changes_at_its_front() {
    for seed in 0..sized(200, 2) as u64 {
        lists_equal_vectors_with::<Value>(seed, |mem, list, random, plain| {
            if random.below(2) == 0 {
                // Others go in at the front, or some way behind it.
                let count = random.below(40);
                let at = random.below(plain.len().min(9) + 1);
                let list = list.opened(mem, at as u32, count as u32);
                let new = (0..count)
                    .map(|_| <Value as Field>::of(random.next()))
                    .collect::<Vec<_>>();
                for (i, v) in (at as u32..).zip(&new) {
                    list.set(mem, i, *v);
                }
                plain.splice(at..at, new);
                return list;
            }
            let most = list.len() as usize + 1;
            let most = if random.below(3) == 0 {
                most
            } else {
                most.min(40)
            };
            let count = random.below(most);
            plain.drain(..count);
            list.without_first(mem, count as u32)
        });
    }
}

/// What a queue let go of is reclaimed while the queue goes on, and what it holds stays.
#[test]
fn a_queue_keeps_the_room_that_it_needs() {
    let heap = Heap::new(&[Kind::of::<Lists>()], 1 << 32);
    let mut world = World::new(&heap);
    let (owner, _) = world.mem.make::<Lists>(0);
    world.set_anchor(owner);
    let mut held = Vec::new();
    // Longer than a block.
    let length = sized(100, 40);
    for i in 0..sized(200_000, 180) as i32 {
        let mem = &mut world.mem;
        let mut list = std::mem::take(&mut mem.edit(owner).values);
        let (r, _) = mem.make::<Lists>(0);
        mem.edit(r).words = List::default().push(mem, i as u32);
        list = list.push(mem, Value::handle::<LISTS, _>(r));
        if list.len() as usize > length {
            let first = list.get(mem, 0).expect("the first of many");
            let first = first.as_handle::<LISTS, Lists>().expect("a record");
            let number = mem.get(first).words.get(mem, 0);
            assert_eq!(number, Some(i as u32 - length as u32));
            list = list.without_first(mem, 1);
        }
        mem.edit(owner).values = list;
        if i % sized(10_000, 45) as i32 == 0 {
            world.collect_all();
            held.push(heap.held());
        }
    }
    assert!(held[held.len() - 1] <= held[1] * 2, "{held:?}");
}

/// A list that grows at its front keeps the places that it was given, and moves seldom.
#[test]
fn a_list_grows_at_its_front() {
    let heap = Heap::new(&[Kind::of::<Lists>()], 1 << 32);
    let mut world = World::new(&heap);
    let count = sized(200_000, 600) as i32;
    let mut list = List::default();
    for i in 0..count {
        list = list.opened(&mut world.mem, 0, 1);
        list.set(&mut world.mem, 0, Value::int(i));
    }
    assert!(list.iter(&world.mem).eq((0..count).rev().map(Value::int)));
    // Eight bytes each, in blocks written for the list and for those before it, each of which was half as long.
    let most = sized(count as usize * 8 * 5, usize::MAX);
    assert!(heap.held() < most, "{}", heap.held());
}

/// A block that is copied and then dies leaves nothing in the table for the next fork to share: the other side, whose
/// places begin elsewhere, would find a node with nothing in it that is not its own to take out.
#[test]
fn a_fork_shares_no_empty_node() {
    let heap = heap();
    let mut world = World::new(&heap);
    let (anchor, _) = world.mem.make::<Wide>(4);
    world.set_anchor(anchor);
    // Sixteen blocks of 21 places in use, the last filled to its end by a record that dies, so that no block is open.
    let last = (0..16).map(|_| world.mem.make::<Wide>(20).0).last();
    let last = last.expect("sixteen records");
    world.mem.make::<Wide>(10);
    world.mem.edit(anchor).cells[0] = Value::handle::<WIDE, _>(last);
    drop(world.fork());
    world.mem.edit(last).count = 1;
    world.mem.edit(anchor).cells[0] = Value::HOLE;
    world.collect_all();
    let other = world.fork();
    let _one = world.switch(other);
    let (r, _) = world.mem.make::<Node>(0);
    world.mem.edit(anchor).cells[1] = Value::handle::<NODE, _>(r);
    world.collect_all();
    assert!(world.mem.stands(r));
}

/// Two threads write records in blocks their worlds share, one that fills its block and one that does not, and read
/// them back: whoever wrote in place would be seen by the other, and by Miri.
#[test]
fn two_threads_write_the_blocks_they_share() {
    let heap = heap();
    let mut world = World::new(&heap);
    let (full, _) = world.mem.make::<Wide>(31);
    let (small, _) = world.mem.make::<Wide>(3);
    let kept = Value::handle::<WIDE, _>(small);
    world.mem.edit(full).cells[30] = kept;
    world.set_anchor(full);
    let roots = [world.fork(), world.fork()];
    std::thread::scope(|scope| {
        for (side, root) in roots.into_iter().enumerate() {
            let heap = &heap;
            scope.spawn(move || {
                let mut world = World::new(heap);
                world.switch(root);
                for i in 0..20 {
                    let value = Value::int((side * 100 + i) as i32);
                    world.mem.edit(full).cells[i] = value;
                    world.mem.edit(small).cells[i % 3] = value;
                    assert_eq!(world.mem.get(full).cells[i], value);
                    assert_eq!(world.mem.get(small).cells[i % 3], value);
                }
                let first = Value::int((side * 100) as i32);
                assert_eq!(world.mem.get(full).cells[0], first);
            });
        }
    });
    assert_eq!(world.mem.get(full).cells[..30], [Value::HOLE; 30]);
}

/// Threads take worlds that share blocks from one list, run each a while, fork it and put both sides back, so every world
/// is run by many threads in turn while its sisters run on others.
#[test]
fn threads_run_worlds_that_share_blocks() {
    let heap = heap();
    let empty = heap.held();
    let mut first = World::new(&heap);
    let mut random = Random(1);
    let mut model = begin(&mut first);
    for _ in 0..sized(500, 25) {
        step(&mut first, &mut model, &mut random);
    }
    let list = Mutex::new(vec![(first.fork(), model.clone()), (first.fork(), model)]);
    drop(first);
    std::thread::scope(|scope| {
        for seed in 0..sized(4, 3) {
            let (heap, list) = (&heap, &list);
            scope.spawn(move || {
                let mut random = Random(seed as u64 + 2);
                let mut world = World::new(heap);
                for _ in 0..sized(300, 4) {
                    let Some((root, mut model)) = list.lock().expect("no thread failed").pop()
                    else {
                        std::thread::yield_now();
                        continue;
                    };
                    world.switch(root);
                    check(&mut world, &mut model);
                    for _ in 0..random.below(sized(100, 12)) {
                        step(&mut world, &mut model, &mut random);
                    }
                    if random.below(3) == 0 {
                        world.collect_all();
                    }
                    let mut back = vec![(world.fork(), model.clone())];
                    if random.below(4) != 0 {
                        back.push((world.switch(World::new(heap).fork()), model));
                    }
                    let mut list = list.lock().expect("no thread failed");
                    list.append(&mut back);
                    let place = random.below(list.len());
                    list.rotate_left(place);
                    list.truncate(8);
                }
            });
        }
    });
    drop(list);
    assert_eq!(heap.held(), empty, "units left after every world is gone");
    heap.trim();
}

#[test]
#[should_panic(expected = "names a record of kind 2")]
fn a_handle_of_another_world_is_not_read_as_another_kind() {
    let heap = heap();
    let (mut one, mut two) = (World::new(&heap), World::new(&heap));
    let (r, _) = one.mem.make::<Node>(0);
    two.mem.make::<Wide>(4);
    two.mem.edit(r);
}

/// A world that makes more than the heap may take rests before a step finds none left, and goes on once another world went.
#[test]
fn a_heap_at_its_ceiling_says_so_between_steps() {
    let ceiling = if cfg!(miri) { 1 << 19 } else { 1 << 26 };
    let heap = Heap::new(&[Kind::of::<Node>(), Kind::of::<Wide>()], ceiling);
    let mut world = World::new(&heap);
    let build = |world: &mut World| {
        let mut last = Value::HOLE;
        loop {
            // Large ones, so that few of them fill the heap.
            let (r, node) = world.mem.make::<Wide>(28);
            node.cells[0] = last;
            last = Value::handle::<WIDE, _>(r);
            world.set_anchor(r);
            if world.mem.full() {
                world.collect();
                if !heap.has_room() {
                    return;
                }
            }
        }
    };
    build(&mut world);
    let held = world.held();
    assert!(
        held * 4 > ceiling && held < ceiling,
        "{held} of {ceiling} bytes were used"
    );
    let full = world.switch(World::new(&heap).fork());
    drop(full);
    assert!(heap.has_room(), "what a world held is free once it is gone");
    build(&mut world);
}

/// Those that nothing names any more are not shown, in whatever block they lie and whoever shares it.
#[test]
fn each_record_that_a_world_reaches_is_shown_once() {
    let heap = Heap::new(&[Kind::of::<Node>(), Kind::of::<Wide>()], 1 << 30);
    let mut world = World::new(&heap);
    let mut top = Value::default();
    for count in 0..200 {
        let (r, node) = world.mem.make::<Node>(0);
        (node.count, node.left) = (count, top);
        // Every third is left out of the chain, with a wide one between.
        if count % 3 != 0 {
            top = Value::handle::<NODE, _>(r);
            world.set_anchor(r);
        }
        let _ = world.mem.make::<Wide>(3);
        if count == 100 {
            drop(world.fork());
        }
    }
    let mut shown = Vec::new();
    let count = world.each::<Node>(&mut |r, node| {
        assert_eq!(world.mem.get(r).count, node.count);
        shown.push(node.count);
    });
    let expected: Vec<u32> = (0..200).filter(|count| count % 3 != 0).collect();
    assert_eq!((shown, count), (expected, 133));
}

/// Of those made since a moment also what a record of before names by now, though a world that stands beside this one shares that record: once
/// the world was forked again only where it is said what it was before.
#[test]
fn each_record_made_since_is_shown() {
    let heap = Heap::new(&[Kind::of::<Node>()], 1 << 30);
    let mut world = World::new(&heap);
    let (old, _) = world.mem.make::<Node>(0);
    let (top, node) = world.mem.make::<Node>(0);
    node.left = Value::handle::<NODE, _>(old);
    world.set_anchor(top);
    let beside = world.fork();
    let from = world.now();
    for count in [1, 2, 3] {
        let (r, node) = world.mem.make::<Node>(0);
        node.count = count;
        if count < 3 {
            let to = world.mem.edit(if count == 1 { old } else { top });
            to.right = Value::handle::<NODE, _>(r);
        }
    }
    let shown = |world: &World, from, before: Option<&Root>| {
        let mut shown = Vec::new();
        let reached = world.reached(from, before);
        world.each_of::<Node>(&reached, &mut |_, node| shown.push(node.count));
        shown
    };
    for before in [None, Some(&beside)] {
        assert_eq!(shown(&world, from, before), [1, 2]);
        assert_eq!(shown(&world, 0, before), [0, 0, 1, 2]);
    }
    let again = world.fork();
    assert_eq!(shown(&world, from, None), []);
    assert_eq!(shown(&world, from, Some(&beside)), [1, 2]);
    // The same where the table of the one has more levels than that of the other.
    for _ in 0..40_000 {
        world.mem.make::<Node>(0);
    }
    assert_eq!(shown(&world, from, Some(&beside)), [1, 2]);
    let mine = world.switch(beside);
    assert_eq!(shown(&world, from, None), []);
    drop((mine, again));
}

/// Bytes read and written through `load` and `store` beside the same through words and a plain vector, in worlds that fork.
#[test]
fn bytes_are_the_same_whoever_goes_over_them() {
    let heap = Heap::new(&[Kind::of::<Lists>()], 1 << 30);
    let mut random = Random(11);
    let mut world = World::new(&heap);
    let words = sized(40_000, 600) as u32;
    let list = List::<u64>::with_room(&mut world.mem, words).lengthened(words);
    let (row, new) = world.mem.make::<Lists>(0);
    new.longs = list;
    let list = *new.longs;
    world.set_anchor(row);
    let mut bytes = vec![0_u8; words as usize * 8];
    let mut kept: Vec<(Root, Vec<u8>)> = Vec::new();
    for turn in 0..sized(200_000, 4000) {
        let at = random.below(bytes.len() - 8);
        let bits = random.next();
        let mem = &mut world.mem;
        match random.below(7) {
            0 => {
                list.store::<1>(mem, at as u64, bits);
                bytes[at] = bits as u8;
            }
            1 => {
                list.store::<4>(mem, at as u64, bits);
                bytes[at..at + 4].copy_from_slice(&bits.to_le_bytes()[..4]);
            }
            2 => {
                list.store::<8>(mem, at as u64, bits);
                bytes[at..at + 8].copy_from_slice(&bits.to_le_bytes());
            }
            3 => {
                let at = at / 8 * 8;
                list.set(mem, at as u32 / 8, bits);
                bytes[at..at + 8].copy_from_slice(&bits.to_le_bytes());
            }
            4 => {
                let at = at / 8 * 8;
                let word = u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight"));
                assert_eq!(list.get(mem, at as u32 / 8), Some(word));
            }
            _ => {
                let mut expected = [0; 8];
                expected[..2].copy_from_slice(&bytes[at..at + 2]);
                assert_eq!(list.load::<2>(mem, at as u64), u64::from_le_bytes(expected));
                let whole = u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight"));
                assert_eq!(list.load::<8>(mem, at as u64), whole);
            }
        }
        if turn % sized(5000, 700) == 0 {
            kept.push((world.fork(), bytes.clone()));
            let other = random.below(kept.len());
            let (root, others) = kept.swap_remove(other);
            kept.push((world.switch(root), std::mem::replace(&mut bytes, others)));
            world.collect_all();
        }
    }
}
