//! Runs each file as a script of one empty HTML document, on the path that the examples of its unknowns take, and prints what it
//! prints, then how it ended.

use renderer_compile::compiler;
use renderer_heap::{Heap, World};
use renderer_js::finish;
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::store::Store;

fn main() {
    let store = Store::with(renderer_web::tables(true));
    let kinds = [renderer_js::KINDS, renderer_dom::KINDS, renderer_web::KINDS].concat();
    let mut world = World::new(&Heap::new(&kinds, 1 << 32));
    let mut interpreter = Interpreter::new(&store);
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    renderer_web::open(
        &mut interpreter,
        &mut world.mem,
        &renderer_web::visit::Visit::default(),
    );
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
        interpreter.enter(&mut world.mem, &mut world.stack, path, code);
        let end = loop {
            match finish(&mut interpreter, &mut world, 100_000) {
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
                println!("{file}: threw {}", interpreter.show(&world.mem, error));
                return;
            }
            end => {
                println!("{file}: rests at {end:?}");
                return;
            }
        }
    }
}
