//! What it costs to run many worlds in turn: each script given runs in several worlds of one fork, a turn of `quantum`
//! instructions at a time, and the time for an instruction is compared with that of one world run in one go.

use renderer_base::Work;
use renderer_compile::compiler;
use renderer_heap::World;
use renderer_js::heap;
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::store::Store;
use std::collections::VecDeque;

fn processor() -> f64 {
    let stat =
        std::fs::read_to_string("/proc/self/schedstat").expect("Linux's scheduler statistics");
    let ran = stat.split(' ').next().and_then(|v| v.parse::<f64>().ok());
    ran.expect("nanoseconds this process ran")
}

/// Nanoseconds an instruction and turns, over `total` instructions.
fn run(source: &str, worlds: usize, quantum: u32, total: u64) -> (f64, u64) {
    let store = Store::new();
    let code = compiler::compile(&store, source).expect("a script that is read");
    let mut world = World::new(&heap(1 << 32));
    let mut interpreter = Interpreter::new(&store);
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    interpreter.enter(&mut world.mem, &mut world.stack, path, code);
    // Every world makes what the script makes at its start before the first switch.
    let mut work = Work::new(400_000);
    while let Rest::Missing(code) =
        interpreter.run(&mut world.mem, &mut world.stack, path, &mut work)
    {
        renderer_js::make(&store, code, quantum).expect("built");
    }
    let mut others: VecDeque<_> = (1..worlds).map(|_| world.fork()).collect();
    let (mut done, mut turns) = (0, 0);
    let before = processor();
    while done < total {
        let mut work = Work::new(quantum);
        match interpreter.run(&mut world.mem, &mut world.stack, path, &mut work) {
            Rest::Quantum => {}
            Rest::Missing(code) => renderer_js::make(&store, code, quantum).expect("built"),
            Rest::Full => world.collect(),
            end => panic!("the script ended before {total} instructions: {end:?}"),
        }
        done += work.charged();
        turns += 1;
        if let Some(next) = others.pop_front() {
            others.push_back(world.switch(next));
        }
    }
    ((processor() - before) / done as f64, turns)
}

fn main() {
    for path in std::env::args().skip(1) {
        let source = std::fs::read_to_string(&path).expect("a script");
        let total = 30_000_000;
        let (alone, _) = run(&source, 1, 1 << 20, total);
        println!("{path}: {alone:.2} ns an instruction in one world");
        for worlds in [2, 64] {
            for quantum in [16, 64, 256, 1024, 4096, 65536] {
                let (each, turns) = run(&source, worlds, quantum, total);
                let turn = (each - alone) * total as f64 / turns as f64;
                println!(
                    "  {worlds:3} worlds, {quantum:6} a turn: {each:6.2} ns, {turn:7.0} ns a switch"
                );
            }
        }
    }
}
