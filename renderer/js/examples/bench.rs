//! Runs each script given and writes the processor time it took: this engine's half of js/bench/compare.mjs.

use renderer_compile::compiler;
use renderer_heap::World;
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::store::Store;
use renderer_js::{finish, heap};

/// Milliseconds of processor time of this process, from the kernel's own count.
fn processor() -> f64 {
    let stat =
        std::fs::read_to_string("/proc/self/schedstat").expect("Linux's scheduler statistics");
    let ran = stat.split(' ').next().and_then(|v| v.parse::<f64>().ok());
    ran.expect("nanoseconds this process ran") / 1e6
}

fn main() {
    for file in std::env::args().skip(1) {
        let source = std::fs::read_to_string(&file).expect("a script");
        let store = Store::new();
        let mut world = World::new(&heap(1 << 32));
        let mut interpreter = Interpreter::new(&store);
        let before = processor();
        let code = compiler::compile(&store, &source).expect("a script that is read");
        let path = interpreter.path(&mut world.mem);
        world.set_anchor(path);
        interpreter.enter(&mut world.mem, &mut world.stack, path, code);
        let end = finish(&mut interpreter, &mut world, 1 << 16);
        let after = processor();
        println!(
            "{}\n{:.1} ms",
            interpreter.printed.join("\n"),
            after - before
        );
        assert!(matches!(end, Rest::Done(_)), "{file} threw");
    }
}
