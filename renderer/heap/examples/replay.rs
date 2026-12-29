//! Replays a recording of what the C engine's worlds made and wrote (its format is stated where the recordings lie) on
//! the heap: `zcat site.trace.gz | cargo run --release --example replay`.
//!
//! The recording says when a record died and not what named it, so what lives is handed to each trace. Records have the
//! size this engine gives them: a property or an element takes 8 bytes and an object's head 16. The C engine's bytes
//! beside them are reckoned from the same events with the sizes of its own structures (`c`).

use renderer_heap::{Census, Heap, Kind, List, Ref, Root, Value, World, record};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::rc::Rc;

record! {
    struct Thing = 1 {
        written: u16,
        number: u32,
        prototype: u64,
        cells: [Value],
    }
}
record! {
    struct Extra = 2 {
        gap: u16,
        gap2: u32,
        properties: List,
        elements: List,
    }
}
const THING: u64 = 1;
const EXTRA: u64 = 2;

mod c {
    /// sizeof(CowEntry) with its two index slots and its key in the C engine that was recorded.
    pub const ENTRY: i64 = 296;
    /// sizeof(Flow) there.
    pub const FLOW: i64 = 3088;
}

/// A path between two forks: it stays while a world that ran it does.
struct Stretch {
    before: Option<Rc<RefCell<Stretch>>>,
    /// The records made in it.
    made: Vec<u32>,
    /// What the C engine holds for it, and that sum over all stretches.
    c_bytes: i64,
    total: Rc<RefCell<i64>>,
}

impl Drop for Stretch {
    fn drop(&mut self) {
        *self.total.borrow_mut() -= self.c_bytes;
        let mut before = self.before.take();
        while let Some(mut stretch) = before.and_then(Rc::into_inner).map(RefCell::into_inner) {
            before = stretch.before.take();
        }
    }
}

struct Side {
    root: Option<Root>,
    stretch: Rc<RefCell<Stretch>>,
    young: Vec<u32>,
    /// Keys written, since the last fork, of records made before it.
    keys: HashSet<(u32, u64)>,
}

#[derive(Clone, Default)]
struct Made {
    r: Ref<Thing>,
    /// Bytes in this engine and in the C engine, which are counted in the stretch it was made in.
    bytes: i64,
    c_bytes: i64,
    freed: bool,
    stretch: std::rc::Weak<RefCell<Stretch>>,
}

struct Input {
    bytes: Vec<u8>,
    at: usize,
}

impl Input {
    fn number(&mut self) -> Option<u64> {
        let (mut v, mut shift) = (0, 0);
        loop {
            let b = *self.bytes.get(self.at)?;
            self.at += 1;
            v |= u64::from(b & 127) << shift;
            if b & 128 == 0 {
                return Some(v);
            }
            shift += 7;
        }
    }
}

fn processor() -> f64 {
    let stat =
        std::fs::read_to_string("/proc/self/schedstat").expect("Linux's scheduler statistics");
    let ran = stat.split(' ').next().and_then(|v| v.parse().ok());
    ran.expect("nanoseconds this process ran")
}

/// What the recording has said so far of its worlds and records.
struct Known {
    current: u64,
    sides: HashMap<u64, Side>,
    made: Vec<Made>,
}

struct Replay {
    world: World,
    known: Known,
    total: Rc<RefCell<i64>>,
    switches: u64,
    switch_time: f64,
}

impl Known {
    /// The live records made by the running world: the young ones, or all as far back as no other world shares them.
    fn held(&self, whole: bool) -> Vec<Value> {
        let live = |numbers: &[u32]| {
            let made = numbers
                .iter()
                .map(|n| &self.made[*n as usize])
                .filter(|m| !m.freed);
            made.map(|m| Value::handle::<THING, _>(m.r))
                .collect::<Vec<_>>()
        };
        let side = &self.sides[&self.current];
        if !whole {
            return live(&side.young);
        }
        let mut all = Vec::new();
        let mut next = Some(side.stretch.clone());
        while let Some(stretch) = next {
            all.extend(live(&stretch.borrow().made));
            // One holder is this loop, and one the stretch after it.
            next = stretch
                .borrow()
                .before
                .clone()
                .filter(|before| Rc::strong_count(before) <= 2);
        }
        all
    }
}

impl Replay {
    fn stretch(&self, before: Option<Rc<RefCell<Stretch>>>) -> Rc<RefCell<Stretch>> {
        Rc::new(RefCell::new(Stretch {
            before,
            made: Vec::new(),
            c_bytes: 0,
            total: self.total.clone(),
        }))
    }

    fn collect(&mut self) {
        let known = &self.known;
        self.world.collect_holding(&|whole| known.held(whole));
        self.side().young.clear();
    }

    fn side(&mut self) -> &mut Side {
        self.known
            .sides
            .get_mut(&self.known.current)
            .expect("the running world")
    }

    /// Runs `to`, if the recording has it alive.
    fn switch(&mut self, to: u64) -> bool {
        if to == self.known.current {
            return true;
        }
        let Some(root) = self
            .known
            .sides
            .get_mut(&to)
            .and_then(|side| side.root.take())
        else {
            return false;
        };
        let known = &self.known;
        self.world.collect_holding(&|whole| known.held(whole));
        self.side().young.clear();
        let before = processor();
        let old = self.world.switch(root);
        self.switch_time += processor() - before;
        self.switches += 1;
        self.side().root = Some(old);
        self.known.current = to;
        true
    }

    fn fork(&mut self, child: u64) {
        let known = &self.known;
        let root = self.world.fork_holding(&|whole| known.held(whole));
        self.side().young.clear();
        let before = self.side().stretch.clone();
        let (one, two) = (
            self.stretch(Some(before.clone())),
            self.stretch(Some(before)),
        );
        let side = self.side();
        side.stretch = one;
        side.keys.clear();
        self.known.sides.insert(
            child,
            Side {
                root: Some(root),
                stretch: two,
                young: Vec::new(),
                keys: HashSet::new(),
            },
        );
    }

    /// A world the recording never forked begins at the baseline.
    fn born(&mut self, world: u64) {
        if !self.known.sides.contains_key(&world) {
            let was = self.known.current;
            self.switch(0);
            self.fork(world);
            self.switch(was);
        }
    }

    fn end(&mut self, world: u64) {
        if world == self.known.current {
            self.switch(0);
        }
        self.known.sides.remove(&world);
    }

    fn make(&mut self, kind: u64, c_bytes: i64) {
        // A fork's copy of a call and the solver's own records are none of this engine's.
        if kind & 24 != 0 {
            self.known.made.push(Made::default());
            return;
        }
        let cells = match kind & 7 {
            // An object: 80 bytes of head and 16 a slot in the C engine. One cell more names what grows.
            1 => (c_bytes - 80).max(0) as usize / 16 + 1,
            2 => 1,
            // A node: its parent, siblings and first and last child, its name and its data.
            _ => 8,
        }
        .min(30);
        let number = self.known.made.len() as u32;
        let (r, new) = self.world.mem.make::<Thing>(cells);
        new.number = number;
        let bytes = 16 + 8 * cells as i64;
        let side = self.side();
        side.young.push(number);
        side.stretch.borrow_mut().made.push(number);
        let stretch = Rc::downgrade(&side.stretch);
        self.charge(&stretch, c_bytes);
        self.known.made.push(Made {
            r,
            bytes,
            c_bytes,
            freed: false,
            stretch,
        });
        if self.world.mem.full() {
            self.collect();
        }
    }

    /// Adds to what the C engine holds for a stretch, while it does.
    fn charge(&self, stretch: &std::rc::Weak<RefCell<Stretch>>, bytes: i64) {
        if let Some(stretch) = stretch.upgrade() {
            stretch.borrow_mut().c_bytes += bytes;
            *self.total.borrow_mut() += bytes;
        }
    }

    fn free(&mut self, number: usize) {
        let Some(m) = self
            .known
            .made
            .get_mut(number)
            .filter(|m| !m.freed && !m.r.is_none())
        else {
            return;
        };
        m.freed = true;
        let (stretch, bytes) = (m.stretch.clone(), m.c_bytes);
        self.charge(&stretch, -bytes);
    }

    /// The record of what grew past an object's row, made at the first need.
    fn extra(&mut self, r: Ref<Thing>) -> Ref<Extra> {
        let mem = &mut self.world.mem;
        let last = mem.get(r).cells.len() - 1;
        if let Some(extra) = mem.get(r).cells[last].as_handle::<EXTRA, Extra>() {
            return extra;
        }
        let (made, _) = mem.make::<Extra>(0);
        mem.edit(r).cells[last] = Value::handle::<EXTRA, _>(made);
        made
    }

    /// A write of the running world. Whether the world has the record: a handle of another path may stand for another
    /// record here.
    fn write(&mut self, tag: u8, number: usize, b: u64, elements: bool) -> bool {
        let Some(m) = self.known.made.get(number) else {
            return false;
        };
        let (r, stretch) = (m.r, m.stretch.clone());
        let mem = &self.world.mem;
        if r.is_none() || !mem.stands(r) || mem.get(r).number != number as u32 {
            return false;
        }
        let cells = mem.get(r).cells.len();
        let mut grew = 0;
        match tag {
            7 => {
                let e = self.extra(r);
                let mem = &mut self.world.mem;
                let list =
                    std::mem::take(&mut mem.edit(e).elements).push(mem, Value::int(b as i32));
                mem.edit(e).elements = list;
                grew = 8;
            }
            18 if !elements && (b / 16) as usize > cells => {
                let e = self.extra(r);
                let mem = &mut self.world.mem;
                let mut list = std::mem::take(&mut mem.edit(e).properties);
                while (list.len() as usize) < (b / 16) as usize - cells {
                    list = list.push(mem, Value::UNDEFINED);
                    grew += 8;
                }
                mem.edit(e).properties = list;
            }
            18 => {}
            6 if cells > 1 => {
                let at = (b.wrapping_mul(0x9E3779B97F4A7C15) >> 40) as usize % (cells - 1);
                self.world.mem.edit(r).cells[at] = Value::int(b as i32);
            }
            _ => {
                let written = &mut self.world.mem.edit(r).written;
                *written = written.wrapping_add(1);
            }
        }
        self.known.made[number].bytes += grew;
        if tag == 18 {
            // Its new slots take the place of the old ones, which the record's own bytes stood for.
            let more = b as i64;
            let old = std::mem::replace(&mut self.known.made[number].c_bytes, 80 + more);
            self.charge(&stretch, 80 + more - old);
        } else if self.known.current != 0 {
            let side = self.side();
            let own = stretch
                .upgrade()
                .is_some_and(|s| Rc::ptr_eq(&s, &side.stretch));
            let key = u64::from(tag) << 40 | if matches!(tag, 6 | 7) { b } else { 0 };
            if !own && side.keys.insert((number as u32, key)) {
                let stretch = Rc::downgrade(&side.stretch);
                self.charge(&stretch, c::ENTRY);
            }
        }
        true
    }
}

fn main() {
    let mut input = Input {
        bytes: Vec::new(),
        at: 0,
    };
    std::io::stdin()
        .read_to_end(&mut input.bytes)
        .expect("a recording");
    let heap = Heap::new(&[Kind::of::<Thing>(), Kind::of::<Extra>()], 1 << 32);
    let mut replay = Replay {
        world: World::new(&heap),
        known: Known {
            current: 0,
            sides: HashMap::new(),
            made: vec![Made::default()],
        },
        total: Rc::default(),
        switches: 0,
        switch_time: 0.0,
    };
    let stretch = replay.stretch(None);
    replay.known.sides.insert(
        0,
        Side {
            root: None,
            stretch,
            young: Vec::new(),
            keys: HashSet::new(),
        },
    );
    let every: u64 = std::env::args()
        .nth(1)
        .map_or(2000, |v| v.parse().expect("forks between two lines"));
    let mut base = None;
    let (mut last, mut forks, mut events, mut absent) = (0i64, 0u64, 0u64, 0u64);
    println!(
        "forks | worlds | held, KB | live | dead | empty | nodes | held a live byte | C, KB | a world, KB | C, a world, KB"
    );
    let begun = processor();
    while let Some(&tag) = input.bytes.get(input.at) {
        input.at += 1;
        events += 1;
        let Some(a) = input.number() else { break };
        let pairs = matches!(tag, 1 | 2 | 5 | 6 | 7 | 13 | 14 | 15 | 17 | 18);
        let b = if pairs {
            input.number().unwrap_or(0)
        } else {
            0
        };
        let third = if tag >= 17 {
            input.number().unwrap_or(0)
        } else {
            0
        };
        if matches!(tag, 6..=14 | 16 | 18) {
            last += (a >> 1) as i64 ^ -((a & 1) as i64);
        }
        match tag {
            1 => {
                let was = replay.known.current;
                replay.born(b);
                if replay.switch(b) {
                    replay.fork(a);
                    replay.switch(was);
                    forks += 1;
                    if forks == 1 {
                        base = Some((replay.world.held() as i64, *replay.total.borrow()));
                    }
                    if forks.is_multiple_of(every) {
                        line(&replay, forks, base.expect("set at the first fork"));
                    }
                }
            }
            2 => {
                replay.born(a);
                replay.switch(a);
            }
            3 | 4 if a != 0 => replay.end(a),
            5 => replay.make(a, b as i64),
            6..=13 | 18 => {
                let has = replay.write(tag, last as usize, b, third == 1);
                let own = replay
                    .known
                    .made
                    .get(last as usize)
                    .is_some_and(|m| !m.r.is_none());
                absent += u64::from(!has && own);
            }
            16 => replay.free(last as usize),
            _ => {}
        }
    }
    let ran = processor() - begun;
    line(&replay, forks, base.unwrap_or_default());
    println!(
        "{events} events in {:.0} ms; {absent} writes to records the running world does not have",
        ran / 1e6
    );
    let each = replay.switch_time / replay.switches.max(1) as f64;
    println!(
        "{} switches of {each:.0} ns each, the clock's reading included",
        replay.switches
    );
}

fn line(replay: &Replay, forks: u64, base: (i64, i64)) {
    let worlds = replay.known.sides.len() as i64 - 1;
    let roots = replay
        .known
        .sides
        .values()
        .filter_map(|side| side.root.as_ref());
    let census = Census::of::<Thing>(&replay.world, roots, &|thing| {
        !replay.known.made[thing.number as usize].freed
    });
    let (held, c) = (
        replay.world.held() as i64 + worlds * World::ROOT as i64,
        *replay.total.borrow() + worlds * c::FLOW,
    );
    let each = |now: i64, before: i64| (now - before) as f64 / worlds.max(1) as f64 / 1e3;
    let kb = |bytes: usize| bytes / 1000;
    let live = census.live + census.runs;
    println!(
        "{forks} | {worlds} | {} | {} | {} | {} | {} | {:.2} | {} | {:.1} | {:.1}",
        held / 1000,
        kb(live),
        kb(census.dead),
        kb(census.blocks - live - census.dead),
        kb(census.nodes),
        held as f64 / live as f64,
        c / 1000,
        each(held, base.0),
        each(c, base.1)
    );
}
