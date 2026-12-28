//! How much more work two and four threads do than one, on worlds of one instance: `threads <file>...`, scripts or pages.
//!
//! A script runs to its end in many worlds forked from one that has run a little of it, and a page is parsed in many worlds
//! forked from one that has its text. The threads take the worlds from one queue, a turn at a time.
//!
//! The machine runs other programs too, so what counts is the time a thread ran or waited for another of ours, and not the
//! time it waited for a processor: the kernel tells the two apart.

use renderer_base::{Text, Work};
use renderer_compile::compiler;
use renderer_dom::node;
use renderer_heap::{Heap, Ref, Root, Value, World};
use renderer_html::encoding::{self, Kind};
use renderer_html::{Html, Parser, Rest as Parsed, Start};
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::store::Store;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const WORLDS: usize = 8;
/// Work of a turn.
const TURN: u32 = 65_536;

/// Milliseconds this thread ran, and that it waited for a processor.
fn times() -> [f64; 2] {
    let stat = std::fs::read_to_string("/proc/thread-self/schedstat");
    let stat = stat.expect("Linux's scheduler statistics");
    let mut fields = stat
        .split(' ')
        .map(|ns| ns.parse::<f64>().expect("a time") / 1e6);
    std::array::from_fn(|_| fields.next().expect("two times"))
}

/// What a thread runs worlds with.
struct Runner<'s> {
    store: &'s Store,
    interpreter: Interpreter<'s>,
    html: Html,
    is_page: bool,
}

impl<'s> Runner<'s> {
    fn new(store: &'s Store, is_page: bool) -> Runner<'s> {
        Runner {
            store,
            interpreter: Interpreter::new(store),
            html: Html::new(store),
            is_page,
        }
    }

    /// Gives the world of this thread a turn. Whether it ended.
    fn turn(&mut self, world: &mut World, work: &mut Work) -> bool {
        while !work.is_done() {
            if self.is_page {
                let parser = world.anchor();
                match self.html.parse(self.store, &mut world.mem, parser, work) {
                    Parsed::Done => return true,
                    Parsed::Script(_) => Parser::script_ran(&mut world.mem, parser),
                    Parsed::Full => world.collect(),
                    Parsed::Quantum => {}
                    Parsed::Input | Parsed::Custom => {
                        unreachable!("closed, and nothing is defined")
                    }
                }
            } else {
                let path = world.anchor();
                let rest = self
                    .interpreter
                    .run(&mut world.mem, &mut world.stack, path, work);
                match rest {
                    Rest::Quantum => {}
                    Rest::Full => world.collect(),
                    Rest::Missing(code) => {
                        renderer_js::make(self.store, code, TURN).expect("built")
                    }
                    Rest::Done(_) => return true,
                    end => panic!("the script ended by {end:?}"),
                }
            }
        }
        false
    }
}

/// The world the others are forked from.
fn first(store: &Store, heap: &Arc<Heap>, file: &str, is_page: bool) -> World {
    let bytes = std::fs::read(file).unwrap_or_else(|error| panic!("{file}: {error}"));
    let mut world = World::new(heap);
    if is_page {
        let document = node::document(&mut world.mem, renderer_dom::Home::HTMLDocument, Ref::NONE);
        let start = Start {
            document,
            scripting: true,
            keeps_mode: false,
            shadow_roots: true,
            is_inert: false,
        };
        let parser = Parser::new(&mut world.mem, start);
        world.set_anchor(parser);
        let (units, _) = encoding::text(&bytes, Kind::Html, None, None);
        let text = Value::name(store.intern(Text::from_units(&units)).0);
        Parser::feed(&mut world.mem, parser, text);
        Parser::close(&mut world.mem, parser);
    } else {
        let source = String::from_utf8(bytes).expect("a script in UTF-8");
        let code = compiler::compile(store, &source).expect("a script that is read");
        let mut runner = Runner::new(store, false);
        let path = runner.interpreter.path(&mut world.mem);
        world.set_anchor(path);
        runner
            .interpreter
            .enter(&mut world.mem, &mut world.stack, path, code);
        runner.turn(&mut world, &mut Work::new(TURN));
    }
    world
}

/// Runs every root to its end. Returns the longest any thread was at it, in milliseconds, and the work done.
fn run(
    store: &Store,
    heap: &Arc<Heap>,
    roots: Vec<Root>,
    is_page: bool,
    threads: usize,
) -> (f64, u64) {
    let queue = &Mutex::new(VecDeque::from(roots));
    let take = || queue.lock().expect("no thread panics").pop_front();
    let thread = || {
        let mut runner = Runner::new(store, is_page);
        let mut world = World::new(heap);
        let empty = world.fork();
        let (began, before, mut charged) = (Instant::now(), times(), 0);
        let mut next = take();
        if let Some(root) = next.take() {
            world.switch(root);
            loop {
                let mut work = Work::new(TURN);
                let is_done = runner.turn(&mut world, &mut work);
                charged += work.charged();
                let next = take();
                if is_done {
                    let Some(root) = next else { break };
                    drop(world.switch(root));
                } else if let Some(root) = next {
                    let root = world.switch(root);
                    queue.lock().expect("no thread panics").push_back(root);
                }
            }
        }
        drop(world.switch(empty));
        let [_, waited] = times();
        (
            began.elapsed().as_secs_f64() * 1e3 - (waited - before[1]),
            charged,
        )
    };
    let all: Vec<(f64, u64)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(thread)).collect();
        let all = threads
            .into_iter()
            .map(|t| t.join().expect("no thread panics"));
        all.collect()
    });
    let longest = all.iter().fold(0.0, |most: f64, one| most.max(one.0));
    (longest, all.iter().map(|one| one.1).sum())
}

fn main() {
    for file in std::env::args().skip(1) {
        let is_page = !file.ends_with(".js");
        let store = Store::new();
        let heap = renderer_html::heap(1 << 32);
        let mut world = first(&store, &heap, &file, is_page);
        let copies = if is_page { WORLDS * 40 } else { WORLDS };
        let mut least = [f64::MAX; 3];
        let mut work = None;
        for _ in 0..3 {
            for (i, threads) in [1, 2, 4].into_iter().enumerate() {
                let roots = (0..copies).map(|_| world.fork()).collect();
                let (took, charged) = run(&store, &heap, roots, is_page, threads);
                assert_eq!(
                    *work.get_or_insert(charged),
                    charged,
                    "threads change what the worlds do"
                );
                least[i] = least[i].min(took);
            }
        }
        let [one, two, four] = least;
        println!(
            "{file}: {one:.0} ms, {:.2} times the work with 2 threads, {:.2} with 4",
            one / two,
            one / four
        );
    }
}
