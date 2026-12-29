//! Runs each file as a script of one realm, on the path that the examples of its unknowns take, and prints what it prints, then how it ended.

use renderer_compile::compiler;
use renderer_heap::World;
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::{finish, heap};

fn main() {
    let store = Store::new();
    let mut world = World::new(&heap(1 << 32));
    let mut interpreter = Interpreter::new(&store);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    interpreter.start = now.expect("a time after 1970").as_millis() as f64;
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    for file in std::env::args().skip(1) {
        let bytes = std::fs::read(&file).expect("a file that is read");
        let source = String::from_utf8_lossy(&bytes);
        let code = match compiler::compile(&store, &source) {
            Ok(code) => code,
            Err(error) => {
                println!("{file}: not read: {error:?}");
                continue;
            }
        };
        let script = text::of_str(&mut world.mem, &file);
        interpreter.enter_script(&mut world.mem, &mut world.stack, path, code, script);
        let end = loop {
            match finish(&mut interpreter, &mut world, 100_000) {
                // The path goes the way of its examples.
                Rest::Fork { likely, .. } => {
                    world.mem.edit(path).answer(likely.unwrap_or(true));
                }
                end => break end,
            }
        };
        for line in interpreter.printed.drain(..) {
            println!("{line}");
        }
        match end {
            Rest::Done(_) => {}
            Rest::Thrown(error) => {
                let text = interpreter.show(&world.mem, error);
                println!("{file}: threw {text}");
                return;
            }
            end => {
                println!("{file}: rests at {end:?}");
                return;
            }
        }
    }
}
